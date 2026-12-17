"""Maps the whole chess part of the Obsidian vault (~/estudos) to where it lives now and reports what has no destination.

Called by verify_migration.py. Returns ({destination: item count}, [not migrated]) and appends to `diffs` every mismatch (content that exists in both
places but differs). Read-only on the vault.
"""
import json
import re
from pathlib import Path


def plain(t):
    return re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", t).replace("`", "").replace("*", "").strip()


def section(text, name):
    m = re.search(rf"^## {name}\n(.*?)(?=^## |\Z)", text, re.M | re.S)
    return m.group(1).strip() if m else ""


def same_file(a, b):
    return a.is_file() and b.is_file() and a.read_bytes() == b.read_bytes()


def vault_check(vault, repo, pack2d, pack, course, diffs):
    mapped, missing = {}, []

    def ok(dest, n=1):
        mapped[dest] = mapped.get(dest, 0) + n
        return True

    # 1. Etapas -> reference.json (open) + Calibre ids (personal pack)
    ref = json.loads((course / "reference.json").read_text())
    stages = {s["id"]: s for s in ref["stages"]}
    cal = {}
    if pack and (pack / "courses" / course.name / "reference.json").exists():
        for s in json.loads((pack / "courses" / course.name / "reference.json").read_text())["stages"]:
            cal[(s["id"], )] = {b["title"]: b["calibre"] for b in s["books"]}
    names = {c["name"].lower(): c["id"] for c in json.loads((course / "concepts.json").read_text())}
    for i, path in enumerate(sorted((vault / "Cursos/Xadrez/Etapas").glob("*.md")), 1):
        t, st = path.read_text(), stages.get(str(i))
        if not st:
            missing.append(f"{path.name}: no stage {i} in reference.json")
            continue
        rating = re.search(r"\*\*Rating:\*\* ([^·\n]+?) ·", t)
        goals = [plain(l[2:]).replace("(ver História)", "(ver a linha do tempo)") for l in section(t, "Metas").split("\n") if l.startswith("- ")]
        exam = [plain(l[6:]) for l in section(t, "Exame de saída").split("\n") if l.startswith("- [ ] ")]
        books = []
        for l in section(t, "Livros, em ordem").split("\n"):
            cells = [c.strip() for c in l.strip("|").split("|")]
            if len(cells) >= 4 and cells[0].isdigit():
                m = re.match(r"(.*?)\*(.+?)\*(.*)", cells[1])
                books.append(((m.group(1).strip().rstrip(",").strip(), m.group(2) + m.group(3).strip()) if m else ("", plain(cells[1])), plain(cells[3]), cells[2]))
        cnames = [plain(x) for x in re.split(r" · ", section(t, "Conceitos").replace("\n", " ")) if x.strip()]
        pairs = [
            ("rating", rating.group(1).strip() if rating else "", st["rating"]),
            ("goals", goals, st["goals"]),
            ("exam", exam, [e["text"] for e in st["exam"] if e["id"].startswith("e")]),
            ("books", [(b[0][0], b[0][1], b[1]) for b in books], [(b["author"], b["title"], b["notes"]) for b in st["books"]]),
            ("concepts+topics", sorted(x.lower() for x in cnames), sorted([c["name"].lower() for c in json.loads((course / "concepts.json").read_text()) if c["id"] in st["concepts"]] + [x.lower() for x in st["topics"]])),
        ]
        for what, a, b in pairs:
            if a != b:
                diffs.append(f"{path.name}: {what}: vault={a!r} content={b!r}")
        calib = cal.get((str(i),), {})
        for b in books:
            if calib.get(b[0][1]) != b[2]:
                diffs.append(f"{path.name}: Calibre id of {b[0][1]!r}: vault={b[2]!r} pack={calib.get(b[0][1])!r}")
        ok("content/courses/xadrez/reference.json stages (+ pack reference.json: Calibre ids)")

    # 2. Curso.md
    curso = (vault / "Cursos/Xadrez/Curso.md").read_text()
    about = {a["title"]: a["text"] for a in ref["about"]}
    for name, title in (("A honestidade antes de tudo", "A honestidade antes de tudo"), ("A semana de treino", "A semana de treino"), ("O processo de pensamento", "O processo de pensamento"), ("O papel do Claude", "O papel do coach")):
        body = section(curso, name)
        (title in about and body) and ok("reference.json about")
        if title not in about:
            missing.append(f"Curso.md: section {name}")
    table = [l for l in section(curso, "As etapas").split("\n") if l.startswith("| [[")]
    for l, s in zip(table, ref["stages"]):
        cells = [c.strip() for c in l.strip("|").split("|")]
        if cells[1] != s["rating"].replace(" → ", " → "):
            diffs.append(f"Curso.md stage table: {cells[1]!r} vs {s['rating']!r}")
    ok("reference.json stages (table of stages)", len(table))
    missing += [f"Curso.md: section {h!r} is descriptive (what was in the vault's Gambito at the time) / links to notes that no longer exist; copied to the personal pack legacy-vault/"
                for h in ("O que já está no Gambito", "Mais")]
    for f in ("Curso.md", "Curso.canvas"):
        if not same_file(vault / "Cursos/Xadrez" / f, pack2d / "legacy-vault" / f):
            diffs.append(f"{f}: legacy copy missing or different")
        else:
            ok("personal pack legacy-vault/ (verbatim copy)")
    # dangling links of Curso.md
    for link in sorted(set(re.findall(r"\[\[([^\]|#]+)", curso))):
        if not (list(vault.rglob(link.split("/")[-1] + ".md")) or list(vault.rglob(link.split("/")[-1]))):
            missing.append(f"Curso.md: link [[{link}]] has no note in the vault (already dangling)")

    # 3. Logical Chess
    lc = vault / "Livros/Logical Chess"
    book = (pack / "books/logical-chess") if pack else None
    texts = sorted((lc / "Texto").glob("*.md"))
    if book and book.exists():
        bj = json.loads((book / "book.json").read_text())
        files = {c["file"] for c in bj["chapters"]}
        seen = {}
        for f in texts:
            cid = re.match(r"(\w+) —", f.name).group(1).lower()
            cid = cid + "b" if cid in seen else cid
            seen[cid] = 1
            if cid + ".md" not in files or not same_file(f, book / (cid + ".md")):
                diffs.append(f"Logical Chess text {f.name}: not identical in the pack book")
            else:
                ok("personal pack books/logical-chess/*.md (verbatim)")
        for img in (lc / "Texto/img").iterdir():
            if not same_file(img, book / "img" / img.name):
                diffs.append(f"Logical Chess image {img.name}: missing or different in the pack book")
            else:
                ok("personal pack books/logical-chess/img/ (verbatim)")
    else:
        missing.append("Logical Chess text and images: no pack books dir given")
    pgn = lc / "logical-chess.pgn"
    if same_file(pgn, pack2d / "studies/logical-chess.pgn"):
        n = len(re.findall(r'^\[Event "Logical Chess \d+"\]', pgn.read_text(), re.M))
        ok("personal pack studies/logical-chess.pgn (verbatim; import into the study library; games linked by the book chapters)", 1)
        games = {int(m) for m in re.findall(r"^# Game (\d+)", "\n".join(f.read_text()[:60] for f in texts), re.M)}
        if len(games) != n:
            diffs.append(f"Logical Chess: {len(games)} game chapters in the text vs {n} games in the PGN")
    else:
        diffs.append("logical-chess.pgn: copy missing or different")
    for extra in ("Fichamento", "Mapa", "Destaques"):
        if list(lc.glob(f"*{extra}*")):
            missing.append(f"Logical Chess/{extra}*")

    # 4. generators and outputs
    legacy = repo / "tools/content/legacy"
    for src, dst in [("Ferramentas/xadrez", legacy / "xadrez"), ("Ferramentas/diagramas", legacy / "diagramas")]:
        for f in sorted((vault / src).iterdir()):
            if f.is_dir():
                continue
            if f.suffix == ".py" or f.name in ("motivos.pgn", "finais-conceitos.pgn", "nivelamento.pgn"):
                if same_file(f, dst / f.name):
                    ok("tools/content/legacy/ (verbatim; open: code and CC0 data)")
                else:
                    diffs.append(f"{src}/{f.name}: not identical in tools/content/legacy")
            else:
                missing.append(f"{src}/{f.name}: no destination")
    for f in ("canvas-curso-xadrez.py", "converter-chernev.py"):
        (same_file(vault / "Ferramentas" / f, legacy / f) and ok("tools/content/legacy/ (verbatim)")) or diffs.append(f"Ferramentas/{f}: not identical in legacy")
    for f in sorted((vault / "Ferramentas/diagramas/pgn").glob("*.pgn")):
        (same_file(f, pack2d / "drills" / f.name) and ok("personal pack drills/ (book-derived PGN, verbatim)")) or diffs.append(f"{f.name}: missing or different in the pack drills/")
    for d in sorted((vault / "Ferramentas/diagramas/templates").iterdir()):
        for f in d.iterdir():
            (same_file(f, pack2d / "legacy-templates" / d.name / f.name) and ok("personal pack legacy-templates/ (verbatim)")) or diffs.append(f"{d.name}/{f.name}: missing or different in legacy-templates")
    return mapped, missing
