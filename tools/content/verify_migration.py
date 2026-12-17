"""Compares the vault concept notes with the generated course content and prints every difference (must be empty).

Usage: python3 -I tools/content/verify_migration.py VAULT_CONCEPTS_DIR COURSE_DIR [PACK_DIR [VAULT_ROOT REPO_ROOT PACK_2D_DIR]]
  VAULT_CONCEPTS_DIR: ~/estudos/Cursos/Xadrez/Conceitos   COURSE_DIR: content/courses/xadrez   PACK_DIR: personal pack (<data>/content)
  With VAULT_ROOT (~/estudos), REPO_ROOT (the checkout) and PACK_2D_DIR (the phase 2d pack root) the whole chess part of the vault is mapped (see vault_check):
  stage notes, Curso.md, Logical Chess (text, images, PGN), generators and PGN outputs; anything without a destination is listed as NOT MIGRATED.
Checks per note: concept exists, area/stage/theme, definition text equality, examples (FEN, solution moves, source and link; for
endgames also the caption, the tablebase verdict and the "where to study" line), plus the index order within each stage/area.
Documented differences (reported as NOTE, not as a diff): "Sobrecarga" open examples are Lichess puzzles (the vault's Weteschnik
examples live in the personal pack and are compared there); the vault's fixed suffix on "Onde estudar" (the drill set of the vault) is dropped: the lessons now carry the drills.
"""
import json
import re
import sys
from pathlib import Path

vault, course = Path(sys.argv[1]), Path(sys.argv[2])
pack = Path(sys.argv[3]) / "courses" / course.name if len(sys.argv) > 3 else None
AREA = {"Tática": "tactic", "Padrão de mate": "mate", "Final": "endgame"}
AREAS_VAULT = ("tactic", "mate", "endgame")  # areas added in phase 2d (strategy, opening, practical) are new content, not vault notes
concepts = {c["name"]: c for c in json.loads((course / "concepts.json").read_text()) if c["area"] in AREAS_VAULT}
packed = {p["id"]: p for p in json.loads((pack / "concepts.json").read_text())} if pack and (pack / "concepts.json").exists() else {}
diffs, notes, seen = [], [], set()


def parse(path):
    t = path.read_text()
    fm, body = t.split("---\n", 2)[1:]
    meta = dict(l.split(": ", 1) if ": " in l else (l.rstrip(":"), "") for l in fm.strip().splitlines())
    head = re.search(r"^\*\*(.+?)\*\* ·", body, re.M)
    defin = re.split(r"\n\n", body.split(head.group(0), 1)[1].split("\n", 1)[1].strip(), maxsplit=1)[0].strip() if head else ""
    exs = []
    for blk in re.split(r"^### ", body, flags=re.M)[1:]:
        fen = re.search(r"^FEN: `([^`]+)`(?: · (.+?))?\s*$", blk, re.M)
        sol = re.search(r"^> (?!\[!tip\])(.+)$", blk, re.M)
        link = re.search(r"^\[([^\]]+)\]\(([^)]+)\)", blk, re.M)
        src = re.search(r"^FEN: .*\n(?:\[.*\]\(.*\)|(.+))$", blk, re.M)
        exs.append({"head": blk.split("\n", 1)[0], "fen": fen.group(1), "verdict": fen.group(2) or "", "solution": sol.group(1).split(),
                    "source": link.group(1) if link else (src.group(1) if src and src.group(1) else ""), "link": link.group(2) if link else None})
    study = re.search(r"## Onde estudar\n\n(.+)", body)
    return meta, head.group(1) if head else "", defin, exs, study.group(1) if study else ""


def same(name, what, a, b):
    if a != b:
        diffs.append(f"{name}: {what}: vault={a!r} content={b!r}")


for path in sorted(vault.glob("*.md")):
    if path.name == "Índice.md":
        continue
    name = path.stem
    meta, tipo, defin, exs, study = parse(path)
    c = concepts.get(name)
    if not c:
        diffs.append(f"{name}: missing from content")
        continue
    seen.add(name)
    same(name, "area", AREA[tipo], c["area"])
    same(name, "stage", int(meta["etapa"]), c["stage"])
    same(name, "theme", meta.get("tema_lichess", "").strip(), c["theme"])
    same(name, "definition", defin, c["definition"])
    cex = c["examples"]
    if name == "Sobrecarga":
        notes.append("Sobrecarga: open examples are Lichess puzzles (%d); vault's Weteschnik examples compared with the personal pack" % len(cex))
        cex = packed.get(c["id"], {}).get("examples", []) if pack else []
        if not pack:
            continue
    same(name, "example count", len(exs), len(cex))
    for i, (v, x) in enumerate(zip(exs, cex), 1):
        same(name, f"example {i} FEN", v["fen"], x["fen"])
        same(name, f"example {i} solution", v["solution"], x["solution"])
        if c["area"] != "endgame":
            same(name, f"example {i} source", v["source"], x["source"])
            same(name, f"example {i} link", v["link"], x["link"])
        else:
            same(name, f"example {i} caption", v["head"], x["caption"])
            same(name, f"example {i} verdict", v["verdict"], x["verdict"])
    if c["area"] == "endgame":
        same(name, "study line", re.sub(r"\. As posições desta nota estão no set de drills .*$", "", study), c["study"])
    else:
        train = re.search(r"## Como treinar\n\n(.+)", path.read_text())
        same(name, "how to train", train.group(1) if train else "", c["train"])
for name in concepts:
    if name not in seen:
        diffs.append(f"{name}: in content but not in the vault")
# Index order: stage then area then the vault's index order (names sorted by code point inside each stage/area).
index = (vault / "Índice.md").read_text()
order = re.findall(r"\[\[([^\]]+)\]\]", index)
lesson_order = [c["name"] for c in json.loads((course / "concepts.json").read_text()) if c["area"] in AREAS_VAULT]
by_stage = lambda names: sorted(names, key=lambda n: (concepts[n]["stage"], ["tactic", "mate", "endgame"].index(concepts[n]["area"])))
if [n for n in by_stage(order)] != lesson_order:
    diffs.append("index order differs from lesson order")
if len(sys.argv) > 6:
    sys.path.insert(0, str(Path(__file__).parent))
    from vault_check import vault_check
    mapped, missing = vault_check(Path(sys.argv[4]), Path(sys.argv[5]), Path(sys.argv[6]), Path(sys.argv[3]) if len(sys.argv) > 3 else None, course, diffs)
    print("VAULT MAPPING (items per destination):")
    for dest, n in mapped.items():
        print(f"  {n:4d}  {dest}")
    print("NOT MIGRATED:", len(missing))
    for m in missing:
        print("  -", m)
print(f"vault notes: {len(seen)}  content concepts: {len(concepts)}  index entries: {len(order)}")
print(f"examples compared: {sum(len(concepts[n]['examples']) for n in seen)}")
for n in notes:
    print("NOTE", n)
print("DIFFERENCES:", len(diffs))
print("\n".join(diffs))
sys.exit(1 if diffs else 0)
