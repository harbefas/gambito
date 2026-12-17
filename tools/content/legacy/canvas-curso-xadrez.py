"""Gera Cursos/Xadrez/Curso.canvas — o mapa das 6 etapas — a partir das notas em Cursos/Xadrez/Etapas/.

Uso: python3 Ferramentas/canvas-curso-xadrez.py
Cada etapa vira uma coluna (grupo) com: a nota da etapa, o foco, os livros (da tabela "Livros, em ordem") e o exame de saída.
Regenera do zero (backup .canvas.bak antes). Edite as notas das etapas, não o canvas.
"""
import hashlib
import json
import re
import shutil
from pathlib import Path

DIR = Path(__file__).resolve().parent.parent / "Cursos" / "Xadrez"
COR = ["4", "5", "3", "2", "1", "6"]   # uma cor por etapa, do verde ao roxo


def nid(*key):
    return hashlib.sha1("|".join(map(str, key)).encode()).hexdigest()[:16]


def secao(texto, titulo):
    m = re.search(rf"^## {titulo}\n(.*?)(?=^## |\Z)", texto, flags=re.M | re.S)
    return m.group(1).strip() if m else ""


nodes, edges, anterior = [], [], None
etapas = sorted((DIR / "Etapas").glob("Etapa *.md"))
nodes.append({"id": nid("titulo"), "type": "text", "color": "6", "x": 0, "y": -620, "width": 1100, "height": 220,
              "text": "# Curso de Xadrez — rumo a mestre\n\nComo funciona: [[Cursos/Xadrez/Curso|Curso]] · "
                      "[[Cursos/Xadrez/Conceitos/Índice|Conceitos]] · [[Repertório]] · [[História]]"})
for i, f in enumerate(etapas):
    texto = f.read_text()
    x, larg = i * 820, 740
    foco = texto.split("\n\n")[2].strip()
    livros = [re.sub(r"\s*\|\s*$", "", l).split("|")[2].strip() for l in secao(texto, "Livros, em ordem").splitlines()[2:] if l.startswith("|")]
    exame = [re.sub(r"^- \[ \] ", "", l) for l in secao(texto, "Exame de saída").splitlines() if l.startswith("- [ ]")]
    gid = nid("etapa", i)
    y = -260
    itens = [("file", {"file": f"Cursos/Xadrez/Etapas/{f.name}"}, 110),
             ("text", {"text": f"**Foco**\n\n{foco}"}, 200)]
    if livros:
        itens.append(("text", {"text": "**Livros**\n\n" + "\n".join(f"{k}. {l}" for k, l in enumerate(livros, 1)), "color": "5"},
                      60 + 34 * len(livros)))
    itens.append(("text", {"text": "**Exame de saída**\n\n" + "\n".join(f"- {e}" for e in exame), "color": "3"}, 70 + 44 * len(exame)))
    topo = y
    for k, (tipo, extra, alt) in enumerate(itens):
        nodes.append({"id": nid("item", i, k), "type": tipo, "x": x + 40, "y": y, "width": larg - 80, "height": alt, **extra})
        y += alt + 30
    nodes.append({"id": gid, "type": "group", "label": f.stem, "color": COR[i], "x": x, "y": topo - 80, "width": larg, "height": y - topo + 100})
    if anterior:
        edges.append({"id": nid("e", anterior, gid), "fromNode": anterior, "fromSide": "right", "toNode": gid, "toSide": "left", "label": "exame ✓"})
    anterior = gid

fp = DIR / "Curso.canvas"
if fp.exists():
    shutil.copy(fp, fp.with_suffix(".canvas.bak"))
fp.write_text(json.dumps({"nodes": nodes, "edges": edges}, ensure_ascii=False, indent="\t") + "\n")
print(len(etapas), "etapas,", len(nodes), "cards")
