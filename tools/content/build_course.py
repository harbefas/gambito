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
units, stages = {}, {}
for c in concepts:
    u = units.setdefault((c["stage"], c["area"]), {"id": f"e{c['stage']}-{c['area']}", "title": f"Etapa {c['stage']} · {AREA_NAME[c['area']]}", "lessons": []})
    u["lessons"].append("l-" + c["id"])
for (st, _), u in units.items():
    stages.setdefault(st, {"id": str(st), "title": STAGES[st], "units": []})["units"].append(u)
course = {"id": "xadrez", "title": "Xadrez — do zero ao GM", "description": "Táticas, padrões de mate e finais: uma lição por conceito, com exemplos reais do Lichess e posições verificadas na tablebase.",
          "stages": [stages[k] for k in sorted(stages)]}
out.mkdir(parents=True, exist_ok=True)
dump = lambda p, v: p.write_text(json.dumps(v, ensure_ascii=False, indent=1) + "\n")
dump(out / "course.json", course)
dump(out / "concepts.json", concepts)
dump(out / "lessons.json", lessons)
print(len(concepts), "concepts,", len(lessons), "lessons,", sum(len(s["units"]) for s in course["stages"]), "units;",
      {t: sum(1 for l in lessons for s in l["steps"] if s["type"] == t) for t in ("explain", "move", "tap", "choice", "drill")})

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
