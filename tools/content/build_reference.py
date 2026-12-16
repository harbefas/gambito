"""Builds the reference content from the vault: stage screens + "how it works" (open, no Calibre ids) and, for the personal pack, the Calibre ids and the
Logical Chess book. The timeline is hand-written below (only well-known facts).
Usage: python3 -I tools/content/build_reference.py VAULT_XADREZ_DIR LOGICAL_CHESS_DIR OPEN_COURSE_DIR PACK_DIR
  e.g. ~/estudos/Cursos/Xadrez  ~/estudos/Livros/"Logical Chess"  content/courses/xadrez  /path/to/pack (<data>/content)"""
import json, re, shutil, sys
from pathlib import Path

vault, lc, course, pack = (Path(a) for a in sys.argv[1:5])
concepts = {c["name"].lower(): c["id"] for c in json.loads((course / "concepts.json").read_text())}
plain = lambda t: re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", t).replace("`", "").replace("*", "").strip()

def section(text, name):
    m = re.search(rf"^## {name}\n(.*?)(?=^## |\Z)", text, re.M | re.S)
    return m.group(1).strip() if m else ""

def stage(n, path):
    t = path.read_text()
    rating = re.search(r"\*\*Rating:\*\* ([^·\n]+?) ·", t)
    focus = [l for l in t.split("\n") if l and not l.startswith(("#", "**Rating"))][0]
    goals = [plain(l[2:]) for l in section(t, "Metas").split("\n") if l.startswith("- ")]
    names = [plain(x) for x in re.split(r" · ", section(t, "Conceitos").replace("\n", " ")) if x.strip()]
    ids = [concepts[x.lower()] for x in names if x.lower() in concepts]
    topics = [x for x in names if x.lower() not in concepts]
    books, calibre = [], {}
    for l in section(t, "Livros, em ordem").split("\n"):
        cells = [c.strip() for c in l.strip("|").split("|")]
        if len(cells) < 4 or not cells[0].isdigit(): continue
        m = re.match(r"(.*?)\*(.+?)\*(.*)", cells[1])
        author, title = (m.group(1).strip().rstrip(",").strip(), m.group(2) + m.group(3).strip()) if m else ("", plain(cells[1]))
        notes = plain(cells[3])
        books.append({"title": title, "author": author, "notes": notes}); calibre[title] = cells[2]
    exam = [{"id": f"e{i + 1}", "text": plain(l[6:])} for i, l in enumerate(l for l in section(t, "Exame de saída").split("\n") if l.startswith("- [ ] "))]
    goals = [g.replace("(ver História)", "(ver a linha do tempo)") for g in goals]
    return {"id": str(n), "rating": rating.group(1).strip() if rating else "", "focus": plain(focus), "goals": goals, "concepts": ids, "topics": topics, "books": books, "exam": exam}, calibre

AUTO = {  # stage -> exam id -> auto rule (see docs/course-format.md)
    "1": {"e1": {"kind": "test", "areas": ["tactics", "endgame"], "min": 70}, "e2": {"kind": "rating", "perf": "Rapid", "min": 1200, "days": 30}, "e3": {"kind": "drills", "match": ["classic", "silman"]}},
    "2": {"e1": {"kind": "test", "areas": ["tactics"], "min": 80}, "e2": {"kind": "rating", "perf": "Rapid", "min": 1600, "days": 30}},
    "3": {"e1": {"kind": "test", "areas": ["strategy", "calculation"], "min": 75}, "e2": {"kind": "rating", "perf": "Rapid", "min": 2000, "days": 30}},
}
stages, cal = [], {}
for i, p in enumerate(sorted((vault / "Etapas").glob("*.md")), 1):
    s, c = stage(i, p)
    for e in s["exam"]:
        if e["id"] in AUTO.get(s["id"], {}): e["auto"] = AUTO[s["id"]][e["id"]]
    if s["id"] in "1234" and s["concepts"]:
        s["exam"].append({"id": "x1", "text": "Library concepts of this stage at mastery 2 or more (computed)", "auto": {"kind": "concepts", "min": 2}})
    stages.append(s); cal[s["id"]] = c

curso = (vault / "Curso.md").read_text()
about = []
for name, title in [("A honestidade antes de tudo", "A honestidade antes de tudo"), ("A semana de treino", "A semana de treino"), ("O processo de pensamento", "O processo de pensamento"), ("O papel do Claude", "O papel do coach")]:
    body = section(curso, name).replace("Claude", "o coach").replace("`", "")
    about.append({"title": title, "text": plain(re.sub(r"\[\[([^\]|]*\|)?([^\]]*)\]\]", r"\2", body)).replace("\n- ", "\n• ").replace("\n  - ", "\n   – ")})
about[0]["text"] = about[0]["text"].replace("Chegar a GM", "Chegar a GM")
tl = json.loads((Path(__file__).parent / "timeline.json").read_text())
ref = {"about": about, "stages": stages, "timeline": tl}
(course / "reference.json").write_text(json.dumps(ref, ensure_ascii=False, indent=1))

# Personal pack: Calibre ids per book title, and the book
(pack / "courses" / course.name).mkdir(parents=True, exist_ok=True)
(pack / "courses" / course.name / "reference.json").write_text(json.dumps({"stages": [{"id": k, "books": [{"title": t, "calibre": c} for t, c in v.items()]} for k, v in cal.items()]}, ensure_ascii=False, indent=1))
out = pack / "books" / "logical-chess"
shutil.rmtree(out, ignore_errors=True); (out / "img").mkdir(parents=True)
chapters = []
for f in sorted((lc / "Texto").glob("*.md")):
    cid = re.match(r"(\w+) —", f.name).group(1).lower()
    if any(c["id"] == cid for c in chapters): cid += "b"
    text = f.read_text()
    title = re.match(r"# (.+)", text).group(1).strip()
    g = re.match(r"Game (\d+)", title)
    shutil.copy(f, out / f"{cid}.md")
    chapters.append({"id": cid, "title": title, "file": f"{cid}.md", **({"game": int(g.group(1))} if g else {})})
for img in (lc / "Texto" / "img").iterdir(): shutil.copy(img, out / "img" / img.name)
(out / "book.json").write_text(json.dumps({"id": "logical-chess", "title": "Logical Chess: Move by Move", "author": "Irving Chernev", "chapters": chapters}, ensure_ascii=False, indent=1))
print(len(stages), "stages;", sum(len(s["books"]) for s in stages), "books listed;", sum(len(s["exam"]) for s in stages), "exam items;", len(chapters), "chapters")
