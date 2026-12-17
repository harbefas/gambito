"""Phase 2d: strategy, openings, practical-play content (open course) and the repertoire + Chernev lessons (personal pack).

Usage: uv run --with chess python3 -I tools/content/build_2d.py GEN_DIR COURSE_DIR PACK_DIR
  GEN_DIR: strategy-positions.json (strategy_positions.py), repertoire.json + repertoire.pgn (repertoire.py), chernev.json (chernev_positions.py)
  COURSE_DIR: content/courses/xadrez (read and rewritten in place: previously generated 2d ids are removed first, so the script is idempotent)
  PACK_DIR: personal pack root; writes courses/xadrez-2d/{course,concepts,lessons}.json (merged by id into the xadrez course by the loader,
            never replacing the files of another pack) and repertoire/repertoire.pgn.
Every tap/choice answer is recomputed here with strategy_features.py; every trap line is checked with python-chess and Stockfish.
"""
import json
import random
import re
import shutil
import sys
from pathlib import Path

import chess
import chess.engine

sys.path.insert(0, str(Path(__file__).parent))
import content_2d as C
from strategy_features import *

gen, course, pack = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
rnd = random.Random(2026)
POS = json.loads((gen / "strategy-positions.json").read_text())
REP = json.loads((gen / "repertoire.json").read_text())
CHER = json.loads((gen / "chernev.json").read_text())
COL = {"white": "Brancas", "black": "Pretas"}
COLP = {"white": "brancos", "black": "pretos"}
CB = {"white": chess.WHITE, "black": chess.BLACK}
sq_name = chess.square_name


def side(fen):
    return "Brancas" if chess.Board(fen).turn == chess.WHITE else "Pretas"


# ---- existing course: drop what an earlier run generated ----
concepts = json.loads((course / "concepts.json").read_text())
lessons = json.loads((course / "lessons.json").read_text())
cj = json.loads((course / "course.json").read_text())
OWN_UNITS = {"e1-aberturas", "e2-estrutura", "e2-pratica", "e3-estrategia"}
own_concepts = {c[0] for c in C.STRATEGY} | {c[0] for c in C.OPEN_CONCEPTS} | {c[0] for c in C.PRACTICAL}
own_lessons = set()
for st in cj["stages"]:
    for u in st["units"]:
        if u["id"] in OWN_UNITS:
            own_lessons |= set(u["lessons"])
    st["units"] = [u for u in st["units"] if u["id"] not in OWN_UNITS]
concepts = [c for c in concepts if c["id"] not in own_concepts]
lessons = [l for l in lessons if l["id"] not in own_lessons]
used_fens = {s["fen"] for l in lessons for s in l["steps"] if "fen" in s}

# ---- exercise pools ----
pools = {}
for kind, items in POS.items():
    items = [i for i in items if i["fen"] not in used_fens]
    rnd.shuffle(items)
    pools[kind] = items


def take(kind, n=1, pred=None):
    got = []
    while len(got) < n:
        if not pools.get(kind):
            raise SystemExit(f"pool {kind} exhausted")
        it = pools[kind].pop()
        if pred is None or pred(it):
            used_fens.add(it["fen"])
            got.append(it)
    return got


def sqs(color, names):
    return [chess.parse_square(n) for n in names]


def tap_step(kind, it):
    b, col = chess.Board(it["fen"]), CB.get(it.get("color", "white"))
    c = it.get("color")
    nm = lambda ss: ", ".join(sq_name(s) for s in ss)
    if kind == "isolated":
        ans = isolated(b, col)
        assert sorted(sq_name(s) for s in ans) == sorted(it["answers"])
        return {"type": "tap", "prompt": f"Toque num peão isolado das {COL[c]}.", "fen": it["fen"], "answers": it["answers"],
                "explanation": f"Peões {COLP[c]} isolados: {nm(ans)}. Não há peões {COLP[c]} nas colunas vizinhas."}
    if kind == "doubled":
        ans = doubled(b, col)
        assert len(ans) == 2 and sorted(sq_name(s) for s in ans) == sorted(it["answers"])
        return {"type": "tap", "prompt": f"Toque num dos peões dobrados das {COL[c]}.", "fen": it["fen"], "answers": it["answers"],
                "explanation": f"Os peões {COLP[c]} em {nm(ans)} estão na mesma coluna."}
    if kind == "passed":
        ans = passed(b, col)
        assert sorted(sq_name(s) for s in ans) == sorted(it["answers"])
        return {"type": "tap", "prompt": f"Toque num peão passado das {COL[c]}.", "fen": it["fen"], "answers": it["answers"],
                "explanation": f"Nenhum peão {'preto' if c == 'white' else 'branco'} está à frente de {nm(ans)} nas colunas vizinhas ou na dele."}
    if kind == "backward":
        ans = backward(b, col)
        assert sorted(sq_name(s) for s in ans) == sorted(it["answers"])
        return {"type": "tap", "prompt": f"Toque no peão atrasado das {COL[c]}.", "fen": it["fen"], "answers": it["answers"],
                "explanation": f"O peão em {nm(ans)} ficou atrás dos vizinhos, e a casa à frente dele é atacada por um peão adversário."}
    if kind == "outpost":
        ans = outposts(b, col)
        assert sorted(sq_name(s) for s in ans) == sorted(it["answers"])
        return {"type": "tap", "prompt": f"Toque numa casa que seja posto avançado para as {COL[c]} (5ª ou 6ª fileira, defendida por peão e fora do alcance de peões adversários).",
                "fen": it["fen"], "answers": it["answers"], "explanation": f"Postos avançados das {COL[c]}: {nm(ans)}. Há um peão {COLP[c][:-1]} que a defende e nenhum peão adversário pode atacá-la."}
    if kind == "rook7":
        ans = rooks_7th(b, col)
        assert sorted(sq_name(s) for s in ans) == sorted(it["answers"])
        return {"type": "tap", "prompt": f"Toque na torre das {COL[c]} que está na sétima fileira.", "fen": it["fen"], "answers": it["answers"],
                "explanation": f"A torre em {nm(ans)} está na sétima fileira relativa: ataca peões e prende o rei."}
    if kind == "hanging":
        ans = hanging(b, col)
        assert sorted(sq_name(s) for s in ans) == sorted(it["answers"])
        return {"type": "tap", "prompt": f"Toque num dos peões pendentes das {COL[c]}.", "fen": it["fen"], "answers": it["answers"],
                "explanation": f"Os peões em {nm(ans)} são vizinhos, avançados e sem peões amigos nas colunas ao lado."}
    if kind == "open-file":
        f = "abcdefgh".index(it["file"])
        assert file_status(b, f) == "open"
        return {"type": "tap", "prompt": "Toque numa casa da coluna aberta (sem nenhum peão).", "fen": it["fen"], "answers": [it["file"] + str(r) for r in range(1, 9)],
                "explanation": f"A coluna {it['file']} não tem peões de nenhuma cor: é a única coluna aberta."}
    raise KeyError(kind)


def shuffled(options, ans, key):
    """options with ans first -> (shuffled list, new index)"""
    r = random.Random(key)
    o = list(options)
    r.shuffle(o)
    return o, o.index(options[ans])


def choice_step(kind, it):
    b, fen = chess.Board(it["fen"]), it["fen"]
    key = fen + kind
    if kind == "bishop-pair":
        has = lambda c: len(list(b.pieces(chess.BISHOP, c))) >= 2
        w, k = has(chess.WHITE), has(chess.BLACK)
        opts = ["Brancas", "Pretas", "Os dois lados", "Nenhum dos lados"]
        ans = 2 if w and k else 0 if w else 1 if k else 3
        return {"type": "choice", "prompt": "Quem tem o par de bispos?", "fen": fen, "options": opts, "answer": ans,
                "explanation": ["As Brancas têm os dois bispos e as Pretas não.", "As Pretas têm os dois bispos e as Brancas não.", "Os dois lados têm os dois bispos.", "Nenhum dos lados tem os dois bispos."][ans]}
    if kind == "majority":
        c = random.Random(key).choice(["white", "black"])
        m = majority(b, CB[c])
        opts = ["Na ala da dama (colunas a–d)", "Na ala do rei (colunas e–h)", "Nas duas alas", "Em nenhuma ala"]
        ans = 2 if len(m) == 2 else 0 if m == ["q"] else 1 if m == ["k"] else 3
        q = (wing(b, chess.WHITE, range(4)), wing(b, chess.BLACK, range(4)), wing(b, chess.WHITE, range(4, 8)), wing(b, chess.BLACK, range(4, 8)))
        return {"type": "choice", "prompt": f"Onde as {COL[c]} têm maioria de peões?", "fen": fen, "options": opts, "answer": ans,
                "explanation": f"Ala da dama: Brancas {q[0]} x Pretas {q[1]} peões. Ala do rei: Brancas {q[2]} x Pretas {q[3]}."}
    if kind == "file-status":
        f = "abcdefgh".index(it["file"])
        opts = ["Aberta", "Semiaberta para as Brancas", "Semiaberta para as Pretas", "Fechada"]
        st = file_status(b, f)
        ans = {"open": 0, "half-white": 1, "half-black": 2, "closed": 3}[st]
        return {"type": "choice", "prompt": f"Como está a coluna {it['file']}?", "fen": fen, "options": opts, "answer": ans,
                "explanation": ["Sem peões de nenhuma cor.", "Sem peões brancos, mas com peão preto: semiaberta para as Brancas (as torres brancas pressionam esse peão).",
                                "Sem peões pretos, mas com peão branco: semiaberta para as Pretas.", "Há peões das duas cores."][ans]}
    if kind in ("bishop-good", "bishop-bad"):
        st = bishop_state(b, CB[it["color"]])
        assert st and st[1] == kind.split("-")[1]
        opts = ["Bispo ruim", "Bispo bom", "Nem um nem outro"]
        ans = 0 if st[1] == "bad" else 1
        return {"type": "choice", "prompt": f"Pelo critério da lição, o bispo das {COL[it['color']]} em {sq_name(st[0])} é bom ou ruim?", "fen": fen, "options": opts, "answer": ans,
                "explanation": f"As {COL[it['color']]} têm {st[2]} peões na cor do bispo e {st[3]} na outra: " + ("bispo ruim (4 ou mais, e mais que na outra cor)." if st[1] == "bad" else "bispo bom (no máximo 2 na cor dele).")}
    if kind == "dev-lead":
        dw, db = undeveloped(b, chess.WHITE), undeveloped(b, chess.BLACK)
        opts = ["Brancas", "Pretas", "Igual"]
        ans = 0 if dw < db else 1 if db < dw else 2
        return {"type": "choice", "prompt": "Quem está mais desenvolvido (menos cavalos e bispos nas casas iniciais)?", "fen": fen, "options": opts, "answer": ans,
                "explanation": f"Peças menores ainda em casa: Brancas {dw}, Pretas {db}."}
    if kind == "minority":
        mw = (wing(b, chess.WHITE, range(3)) >= 1 and wing(b, chess.BLACK, range(3)) == wing(b, chess.WHITE, range(3)) + 1)
        mb = (wing(b, chess.BLACK, range(3)) >= 1 and wing(b, chess.WHITE, range(3)) == wing(b, chess.BLACK, range(3)) + 1)
        opts = ["Brancas", "Pretas", "Nenhum dos lados"]
        ans = 0 if mw else 1 if mb else 2
        return {"type": "choice", "prompt": "Na ala da dama (colunas a–c), quem tem a minoria, com um peão a menos que o adversário? O ataque de minoria é dele.", "fen": fen,
                "options": opts, "answer": ans,
                "explanation": f"Colunas a–c: Brancas {wing(b, chess.WHITE, range(3))} peões, Pretas {wing(b, chess.BLACK, range(3))}."}
    raise KeyError(kind)


def finalize(step):
    if step["type"] == "choice" and "fen" in step:
        pass
    return step


KIND_STEP = {"isolated": tap_step, "doubled": tap_step, "passed": tap_step, "backward": tap_step, "outpost": tap_step, "rook7": tap_step, "hanging": tap_step,
             "bishop-pair": choice_step, "majority": choice_step, "dev-lead": choice_step, "minority": choice_step}


def exercises(kind, n):
    """n verified exercise steps of a computed concept kind"""
    if kind == "file":
        out = []
        for i in range(n):
            if i % 2 == 0:
                out.append(tap_step("open-file", take("open-file")[0]))
            else:
                out.append(choice_step("file-status", take("file-status")[0]))
        return out
    if kind == "bishop-state":
        return [choice_step(k, take(k)[0]) for k in [("bishop-bad", "bishop-good", "bishop-bad", "bishop-good", "bishop-bad", "bishop-good")[i % 6] for i in range(n)]]
    return [KIND_STEP[kind](kind, take(kind)[0]) for _ in range(n)]


def highlights_example(kind):
    """An example position for the explain step: (fen, highlights) from the same pool (not reused later)."""
    k = {"file": "open-file", "bishop-state": "bishop-bad"}.get(kind, kind)
    it = take(k)[0]
    if kind == "file":
        return it["fen"], [it["file"] + str(r) for r in range(1, 9)]
    if kind in ("bishop-pair", "majority", "dev-lead", "minority"):
        return it["fen"], []
    return it["fen"], it["answers"]


def explain(c, kind):
    d = {"type": "explain", "text": c[4]}
    if kind:
        fen, hl = highlights_example(kind)
        d["fen"] = fen
        if hl:
            d["highlights"] = hl
    return d


def hand_choice(prompt, options, expl, key):
    o, a = shuffled(options, 0, key)
    return {"type": "choice", "prompt": prompt, "options": o, "answer": a, "explanation": expl}


# ---- strategy ----
new_concepts, new_lessons, units = [], [], {"e2-estrutura": [], "e3-estrategia": []}
REL = {"peao-isolado": ["peao-atrasado", "casa-fraca", "peoes-pendentes"], "peao-dobrado": ["peao-isolado"], "peao-passado": ["maioria-de-peoes"],
       "coluna-aberta": ["setima-fileira"], "casa-fraca": ["posto-avancado", "peao-atrasado", "duas-fraquezas"], "posto-avancado": ["casa-fraca"],
       "peao-atrasado": ["casa-fraca", "peao-isolado"], "peoes-pendentes": ["peao-isolado"], "bom-e-mau-bispo": ["par-de-bispos"],
       "maioria-de-peoes": ["peao-passado", "ataque-de-minoria"], "ataque-de-minoria": ["maioria-de-peoes", "peao-atrasado"], "espaco": ["vantagem-de-desenvolvimento"],
       "profilaxia": ["melhorar-a-pior-peca", "sem-pressa"], "melhorar-a-pior-peca": ["profilaxia"], "duas-fraquezas": ["casa-fraca"], "sem-pressa": ["profilaxia"],
       "rei-ativo-meio-jogo": ["peao-passado"], "par-de-bispos": ["bom-e-mau-bispo"], "vantagem-de-desenvolvimento": ["espaco"], "setima-fileira": ["coluna-aberta"]}
for cid, name, stage, kind, definition in C.STRATEGY:
    unit = "e2-estrutura" if stage == 2 else "e3-estrategia"
    new_concepts.append({"id": cid, "name": name, "area": "strategy", "stage": stage, "theme": "", "definition": definition, "examples": [], "related": REL.get(cid, []),
                         "train": "Faça os exercícios de reconhecimento da lição e, nas suas partidas, procure o traço em cada posição.", "study": C.STUDY_STRATEGY})
    c = (cid, name, stage, kind, definition)
    if kind:
        steps = [explain(c, kind)] + exercises(kind, 3)
        new_lessons.append({"id": "l-" + cid, "title": name, "concepts": [cid], "tier": "learn", "steps": steps})
        new_lessons.append({"id": "p-" + cid, "title": name + " (prática)", "concepts": [cid], "tier": "practice", "steps": exercises(kind, 5)})
        units[unit] += ["l-" + cid, "p-" + cid]
    else:
        steps = [{"type": "explain", "text": definition}] + [hand_choice(p, o, e, cid + str(i)) for i, (p, o, e) in enumerate(C.HAND[cid])]
        new_lessons.append({"id": "l-" + cid, "title": name, "concepts": [cid], "tier": "learn", "steps": steps})
        units[unit].append("l-" + cid)
for unit, stage in (("e2-estrutura", 2), ("e3-estrategia", 3)):
    ids = [c[0] for c in C.STRATEGY if c[2] == stage and c[3]]
    steps = []
    for cid in ids:
        kind = next(c[3] for c in C.STRATEGY if c[0] == cid)
        steps += exercises(kind, 1 if len(ids) > 6 else 2)
    rnd.shuffle(steps)
    new_lessons.append({"id": "cp-" + unit, "title": "Checkpoint: " + ("estrutura de peões e colunas" if stage == 2 else "estrategia: reconhecimento"), "concepts": ids, "checkpoint": True, "steps": steps})
    units[unit].append("cp-" + unit)

# ---- openings ----
unit_open = []
for cid, name, stage, definition in C.OPEN_CONCEPTS:
    new_concepts.append({"id": cid, "name": name, "area": "opening", "stage": stage, "theme": "", "definition": definition, "examples": [],
                         "related": [x[0] for x in C.OPEN_CONCEPTS if x[0] != cid], "train": "Reveja as lições e jogue as aberturas do seu repertório com atenção aos princípios.",
                         "study": "Onde estudar: Chernev, Logical Chess (partidas 1-10); Starting Out (Everyman) para cada abertura do repertório."})
for cid, steps in C.OPEN_STEPS.items():
    name, definition = next((c[1], c[3]) for c in C.OPEN_CONCEPTS if c[0] == cid)
    out = [{"type": "explain", "text": definition}]
    for i, (moves, prompt, options, expl) in enumerate(steps):
        o, a = shuffled(options, 0, cid + str(i))
        s = {"type": "choice", "prompt": prompt, "options": o, "answer": a, "explanation": expl}
        if moves:
            b = chess.Board()
            for m in moves.split():
                b.push_san(m)
            s["fen"] = b.fen()
        out.append(s)
    new_lessons.append({"id": "l-" + cid, "title": name, "concepts": [cid], "tier": "learn", "steps": out})
    unit_open.append("l-" + cid)

eng = chess.engine.SimpleEngine.popen_uci("stockfish")
eng.configure({"Threads": 2, "Hash": 128})


def score(b, depth=16):
    """cp from the point of view of the side to move; mates +-10000"""
    return eng.analyse(b, chess.engine.Limit(depth=depth))["score"].pov(b.turn).score(mate_score=10000)


BLUNDER = {"scholar-defesa": "Nf6"}
PRE_BLUNDER = {"elefante", "noah"}
trap_steps, report = [], []
for tid, title, solver, pre, line, prompt, expl in C.TRAPS:
    b = chess.Board()
    for m in pre.split():
        b.push_san(m)
    start = b.fen()
    assert b.turn == CB[solver], tid
    # Stockfish: the solver's first move is within 50 cp of the best; each reply of the victim loses >= 200 cp against its best alternative.
    info = eng.analyse(b, chess.engine.Limit(depth=16), multipv=8)
    best = info[0]["score"].pov(b.turn).score(mate_score=10000)
    first = b.parse_san(line[0])
    mine = eng.analyse(b, chess.engine.Limit(depth=16), root_moves=[first])["score"].pov(b.turn).score(mate_score=10000)
    assert best - mine <= 50, (tid, "first move", best, mine)
    alts = [b.san(i["pv"][0]) for i in info if tid in BLUNDER and i["pv"][0] != first and best - i["score"].pov(b.turn).score(mate_score=10000) <= 30]
    if tid in PRE_BLUNDER:  # the victim's mistake is the last move played before the exercise position
        bb = chess.Board()
        for m in pre.split()[:-1]:
            bb.push_san(m)
        before = score(bb)
        bb.push_san(pre.split()[-1])
        after = -score(bb)
        assert before - after >= 200, (tid, pre.split()[-1], before, after)
        report.append(f"{tid} {pre.split()[-1]}: {before} -> {after}")
    for i, san in enumerate(line):
        if i == 1 and tid not in PRE_BLUNDER and tid not in BLUNDER:  # the victim's reply is the mistake
            before = score(b)
            b2 = b.copy()
            b2.push_san(san)
            after = -score(b2)
            assert before - after >= 200 or after <= -9000, (tid, san, before, after)
            report.append(f"{tid} {san}: {before} -> {after}")
        b.push_san(line[i])
    if tid in BLUNDER:
        b0 = chess.Board(start)
        b0.push_san(BLUNDER[tid])
        b1 = chess.Board(start)
        before = score(b1)
        b1.push_san(BLUNDER[tid])
        assert before - (-score(b1)) >= 500, (tid, "blunder not big")
        report.append(f"{tid} {BLUNDER[tid]}: {before} -> {-score(b1)}")
    final = score(b)
    assert tid in BLUNDER or b.is_checkmate() or abs(final) >= 150, (tid, "final", final)
    step = {"type": "move", "prompt": prompt, "fen": start, "line": line, "explanation": expl}
    if alts:
        step["alts"] = alts
    trap_steps.append({"type": "explain", "text": f"{title}. " + expl.split(".")[0] + ".", "fen": start} if False else step)
eng.quit()
print("\n".join(report))
intro = {"type": "explain", "text": "Cinco armadilhas conhecidas: três para punir quem cai e duas para não cair. Cada uma foi checada com um engine: o lance de armadilha perde material ou o jogo contra a resposta certa."}
new_lessons.append({"id": "l-armadilhas-da-abertura", "title": "Armadilhas da abertura", "concepts": ["armadilhas-da-abertura"], "tier": "learn", "steps": [intro] + trap_steps})
unit_open.append("l-armadilhas-da-abertura")
# opening checkpoint: choices on principles/families (fresh formulations) + traps are not repeated
cp_open = [hand_choice(p, o, e, "cpo" + str(i)) for i, (p, o, e) in enumerate([
    ("Qual destes lances segue os princípios da abertura?", ["Desenvolver um cavalo para o centro", "Mover a dama para pegar um peão de borda", "Jogar o mesmo bispo três vezes"],
     "Desenvolver peças menores para o centro cumpre as duas primeiras ideias: centro e desenvolvimento."),
    ("1.e4 c6 (Caro-Kann). Que família é essa?", ["Jogo semiaberto", "Jogo aberto", "Jogo fechado"], "1.e4 sem ...e5 é um jogo semiaberto."),
    ("1.d4 Cf6 2.c4 e6 (sem ...d5). Que família é essa?", ["Jogo semifechado (defesa Índia)", "Jogo aberto", "Jogo semiaberto"], "1.d4 sem ...d5 é um jogo semifechado."),
    ("Por que não se deve mover a mesma peça várias vezes na abertura?", ["Perde-se tempo de desenvolvimento", "A peça fica presa à borda", "É proibido pelas regras"],
     "Cada lance a mais com a mesma peça é um lance a menos para desenvolver o resto."),
])]
new_lessons.append({"id": "cp-e1-aberturas", "title": "Checkpoint: aberturas", "concepts": [c[0] for c in C.OPEN_CONCEPTS], "checkpoint": True, "steps": cp_open})
unit_open.append("cp-e1-aberturas")

# ---- practical play ----
unit_prac = []
for cid, name, stage, definition, items in C.PRACTICAL:
    new_concepts.append({"id": cid, "name": name, "area": "practical", "stage": stage, "theme": "", "definition": definition, "examples": [],
                         "related": [x[0] for x in C.PRACTICAL if x[0] != cid], "train": "Aplique nas suas partidas rápidas e anote depois o que funcionou.", "study": "Onde estudar: Yusupov, Build Up Your Chess; Silman, The Amateur's Mind."})
    steps = [{"type": "explain", "text": definition}] + [hand_choice(p, o, e, cid + str(i)) for i, (p, o, e) in enumerate(items)]
    new_lessons.append({"id": "l-" + cid, "title": name, "concepts": [cid], "tier": "learn", "steps": steps})
    unit_prac.append("l-" + cid)
cp = []
for cid, name, stage, definition, items in C.PRACTICAL:
    p, o, e = items[0]
    cp.append(hand_choice(p, o, e, "cp" + cid))
new_lessons.append({"id": "cp-e2-pratica", "title": "Checkpoint: jogo prático", "concepts": [c[0] for c in C.PRACTICAL], "checkpoint": True, "steps": cp})
unit_prac.append("cp-e2-pratica")

# ---- write the open course ----
concepts += new_concepts
lessons += new_lessons
by = {s["id"]: s for s in cj["stages"]}
by["1"]["units"].append({"id": "e1-aberturas", "title": "Aberturas: princípios, famílias e armadilhas", "lessons": unit_open})
by["2"]["units"].append({"id": "e2-estrutura", "title": "Estrutura: peões, colunas e sétima", "lessons": units["e2-estrutura"]})
by["2"]["units"].append({"id": "e2-pratica", "title": "Jogo prático: tempo, defesa e emoção", "lessons": unit_prac})
by["3"]["units"].append({"id": "e3-estrategia", "title": "Estratégia: planos e desequilíbrios", "lessons": units["e3-estrategia"]})
dump = lambda p, v: p.write_text(json.dumps(v, ensure_ascii=False, indent=1) + "\n")
dump(course / "concepts.json", concepts)
dump(course / "lessons.json", lessons)
dump(course / "course.json", cj)

# ---- personal pack: repertoire + Chernev ----
pdir = pack / "courses" / "xadrez-2d"
pdir.mkdir(parents=True, exist_ok=True)
pc, pl, punits = [], [], {"e2-repertorio": [], "e2-estrutura": [], "e3-estrategia": []}


def san_of(tree_nodes, path):
    return [n["san"] for n in path]


def lines_of(tree):
    """main line plus, for every other child of the first node where the opponent branches, that child's first-child chain"""
    prefix, nodes = [], tree["tree"]
    user_white = tree["side"] == "white"
    ply = 0
    while nodes:
        mine = (ply % 2 == 0) == user_white
        if not mine and len(nodes) > 1:
            break
        prefix.append(nodes[0])
        nodes = nodes[0]["children"]
        ply += 1
    out = []
    for first in (nodes or []):
        chain, cur = list(prefix), [first]
        while cur:
            chain.append(cur[0])
            cur = cur[0]["children"]
        out.append(chain)
    return out or [list(prefix)]


def rep_steps(tree, chain):
    user_white = tree["side"] == "white"
    b = chess.Board()
    steps, i = [], 0
    if not user_white:  # the opponent's first move is the starting position of the exercise
        b.push_san(chain[0]["san"])
        i = 1
    while i < len(chain):
        fen, line, expl, mine_n = b.fen(), [], [], 0
        while i < len(chain) and mine_n < 3:
            node = chain[i]
            line.append(node["san"])
            if len(line) % 2 == 1:
                mine_n += 1
                expl.append(f"{node['san']}: {node['games']} partidas de mestres ({round(node['share'] * 100)}% dos lances nesta posição).")
            b.push_san(node["san"])
            i += 1
        steps.append({"type": "move", "prompt": f"{COL[tree['side']]} jogam. Siga o repertório: {tree['title']}.", "fen": fen, "line": line, "explanation": " ".join(expl)})
    return steps


for tid, tree in REP.items():
    rc = "rep-" + tid
    pc.append({"id": rc, "name": tree["title"], "area": "opening", "stage": 2, "theme": "", "definition": C.PLANS[tid] + " (Lances do repertório: banco de partidas de mestres do Lichess.)", "examples": [],
               "related": ["principios-da-abertura", "familias-de-aberturas"], "train": "Percorra as linhas da lição e jogue o repertório em partidas de treino.", "study": "Onde estudar: o capítulo de estudo importado deste repertório."})
    chains = lines_of(tree)
    for n, chain in enumerate(chains[:4], 1):
        last = next((x["san"] for x in chain if x is not None), "")
        steps = [{"type": "explain", "text": C.PLANS[tid]}] if n == 1 else []
        steps += rep_steps(tree, chain)
        title = f"{tree['title']}: linha {n}"
        pl.append({"id": f"{rc}-{n}", "title": title, "concepts": [rc], "steps": steps})
        punits["e2-repertorio"].append(f"{rc}-{n}")
CH_KEEP = {("peao-isolado", "08", 20), ("coluna-aberta", "08", 23), ("coluna-aberta", "17", 27), ("setima-fileira", "23", 26), ("posto-avancado", "19", 25),
           ("par-de-bispos", "14", 25), ("par-de-bispos", "04", 15), ("peao-dobrado", "04", 15), ("espaco", "03", 18), ("profilaxia", "11", 18),
           ("sem-pressa", "27", 8), ("peao-atrasado", "24", 9)}
known = {c[0]: (c[1], c[2], c[4]) for c in C.STRATEGY}
nch = 0
for cid, items in CHER.items():
    for it in items:
        if (cid, it["game"], it["ply"]) not in CH_KEEP:
            continue
        name, stage, definition = known[cid]
        b = chess.Board(it["fen"])
        text = re.sub(r"\s+", " ", it["text"]).strip()
        step = {"type": "move", "prompt": f"{side(it['fen'])} jogam, partida {int(it['game'])} de Logical Chess. Chernev explica o conceito «{name}». Qual lance ele faz?", "fen": it["fen"], "line": [it["san"]],
                "explanation": f"Chernev: {text}"}
        if it["alts"]:
            step["alts"] = it["alts"]
        lid = f"ch-{cid}-{int(it['game'])}"
        pl.append({"id": lid, "title": f"{name}: Chernev, partida {int(it['game'])}", "concepts": [cid], "steps": [{"type": "explain", "text": definition}, step]})
        punits["e2-estrutura" if stage == 2 else "e3-estrategia"].append(lid)
        nch += 1
pcj = {"id": "xadrez", "title": "", "description": "", "stages": [
    {"id": "2", "title": "", "units": [{"id": "e2-repertorio", "title": "Repertório: Ruy Lopez, Alapin, Avanços, Caro-Kann, Índia do Rei", "lessons": punits["e2-repertorio"]},
                                        {"id": "e2-estrutura", "title": "", "lessons": punits["e2-estrutura"]}]},
    {"id": "3", "title": "", "units": [{"id": "e3-estrategia", "title": "", "lessons": punits["e3-estrategia"]}]}]}
dump(pdir / "course.json", pcj)
dump(pdir / "concepts.json", pc)
dump(pdir / "lessons.json", pl)
(pack / "repertoire").mkdir(exist_ok=True)
shutil.copy(gen / "repertoire.pgn", pack / "repertoire" / "repertoire.pgn")
print(f"open: {len(new_concepts)} concepts, {len(new_lessons)} lessons; units e1-aberturas {len(unit_open)}, e2-estrutura {len(units['e2-estrutura'])}, e2-pratica {len(unit_prac)}, e3-estrategia {len(units['e3-estrategia'])}")
print(f"pack: {len(pc)} concepts, {len(pl)} lessons ({len(punits['e2-repertorio'])} repertoire lines, {nch} Chernev)")
