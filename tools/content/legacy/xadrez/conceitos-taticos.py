"""Notas de conceito táticos (motivos e padrões de mate) com exemplos reais do banco de puzzles do Lichess.

Uso: uv run --with chess python3 -I Ferramentas/xadrez/conceitos-taticos.py lichess_db_puzzle.csv.zst Cursos/Xadrez/Conceitos motivos.pgn

Para cada conceito: 2 puzzles populares (≥ 90%, ≥ 1000 jogadas), rating 600–1400 (mates raros: até 1800), sorteados com
semente fixa. Cada nota tem definição, etapa, os exemplos (tabuleiro em texto, solução em SAN, link do Lichess) e como treinar.
"Sobrecarga" não tem tema no Lichess: os exemplos vêm do capítulo "overloading" do Weteschnik (já verificado).
motivos.pgn junta todos os exemplos num set de Woodpecker, com [Theme] = nome do conceito.
"""
import csv
import random
import subprocess
import sys
from pathlib import Path

import chess
import chess.pgn

zst, out, pgn_out = sys.argv[1], Path(sys.argv[2]), sys.argv[3]
WETESCHNIK = Path(__file__).resolve().parent.parent / "diagramas/pgn/weteschnik-woodpecker.pgn"
random.seed(2026)

T = "Tática"
M = "Padrão de mate"
# nome: (tipo, tema do Lichess, etapa, definição)
C = {
    "Garfo": (T, "fork", 1, "Uma peça ataca duas (ou mais) peças inimigas ao mesmo tempo; o adversário só consegue salvar uma. O cavalo é o mestre do garfo, mas qualquer peça — até o peão — pode garfar."),
    "Cravada": (T, "pin", 1, "Uma peça atacada não pode sair da linha porque exporia uma peça mais valiosa atrás dela. Se atrás está o rei, a cravada é *absoluta* (sair é ilegal); se é outra peça, é *relativa* (sair é possível, mas custa caro)."),
    "Espeto": (T, "skewer", 1, "O inverso da cravada: ataca-se em linha a peça mais valiosa; quando ela sai, a peça de trás fica exposta e é capturada."),
    "Ataque descoberto": (T, "discoveredAttack", 1, "Uma peça sai da frente e *descobre* o ataque de outra (dama, torre ou bispo) que estava atrás dela na mesma linha. A peça que sai pode criar uma segunda ameaça — aí são duas ameaças de uma vez."),
    "Xeque descoberto": (T, "discoveredCheck", 2, "Ataque descoberto em que a peça descoberta dá xeque. Como o adversário precisa responder ao xeque, a peça que se moveu fica livre para capturar ou ameaçar o que quiser."),
    "Xeque duplo": (T, "doubleCheck", 2, "Duas peças dão xeque ao mesmo tempo (normalmente por um xeque descoberto em que a peça que sai também dá xeque). Não dá para bloquear nem capturar as duas: o rei é obrigado a se mover."),
    "Peça pendurada": (T, "hangingPiece", 1, "Peça sem defesa suficiente, que pode simplesmente ser capturada. É o erro mais comum abaixo de 1200 — dos dois lados. A checagem final de cada lance existe para isso."),
    "Ataque duplo": (T, "fork", 1, "Um lance que cria duas ameaças ao mesmo tempo (atacar duas peças, ou uma peça e uma ameaça de mate). O garfo é o caso mais conhecido; os exemplos aqui são garfos de dama e de outras peças."),
    "Desvio": (T, "deflection", 2, "Forçar uma peça defensora a sair da casa ou da linha onde cumpre uma função (defender uma peça, uma casa de mate, uma linha). Geralmente com xeque, captura ou sacrifício."),
    "Atração": (T, "attraction", 2, "Forçar — quase sempre com um sacrifício — uma peça inimiga, muitas vezes o rei, a ir para uma casa onde ela fica exposta a um garfo, a um xeque ou ao mate."),
    "Eliminação do defensor": (T, "capturingDefender", 2, "Capturar (ou trocar) a peça que defende outra peça ou uma casa-chave; depois disso, o que ela defendia cai."),
    "Sobrecarga": (T, None, 2, "Uma peça inimiga tem duas tarefas defensivas ao mesmo tempo e não consegue cumprir as duas: ataca-se uma, ela responde, e a outra fica sem defesa."),
    "Interferência": (T, "interference", 3, "Colocar uma peça entre a peça inimiga e aquilo que ela defende, cortando a linha de defesa — muitas vezes com sacrifício."),
    "Desobstrução": (T, "clearance", 3, "Liberar uma casa, fila, coluna ou diagonal — frequentemente sacrificando a peça que a ocupa — para que outra peça a use com efeito decisivo."),
    "Lance intermediário": (T, "intermezzo", 2, "Em vez da resposta \"natural\" (por exemplo, recapturar), joga-se antes um lance forçante — um xeque, uma ameaça maior — que muda a conta. Também chamado *zwischenzug*."),
    "Raio X": (T, "xRayAttack", 3, "Uma peça de longo alcance age *através* de outra na mesma linha: ataca ou defende uma casa que fica atrás de uma peça (própria ou inimiga), e o efeito aparece quando essa peça sai ou é trocada."),
    "Peça presa": (T, "trappedPiece", 2, "Peça sem casas de fuga seguras; basta atacá-la para ganhá-la. Bispos e cavalos na borda são as vítimas clássicas."),
    "Sacrifício": (T, "sacrifice", 2, "Entregar material de propósito para obter algo maior: mate, mais material de volta ou uma vantagem decisiva de posição."),
    "Lance silencioso": (T, "quietMove", 3, "Um lance sem xeque e sem captura que cria uma ameaça impossível de parar ou prepara a combinação. É o lance que a gente não vê porque só procura os forçantes."),
    "Lance defensivo": (T, "defensiveMove", 3, "O único lance que evita a perda: defender também é tática. Treina a ver as ameaças do adversário antes de pensar nas suas."),
    "Promoção": (T, "promotion", 1, "Levar um peão até a última fila e trocá-lo por outra peça (quase sempre a dama). Muitas combinações existem só para abrir caminho a um peão."),
    "Subpromoção": (T, "underPromotion", 3, "Promover a cavalo, torre ou bispo em vez de dama — para dar xeque com o cavalo, ou para evitar um afogamento."),
    "Ataque a f2 e f7": (T, "attackingF2F7", 1, "As casas f2 e f7 só são defendidas pelo rei no começo da partida: são o alvo das armadilhas e ataques de abertura mais comuns."),
    "Rei exposto": (T, "exposedKing", 2, "Um rei sem a proteção dos seus peões e peças vira alvo de xeques sucessivos; a tática nasce da fraqueza da posição dele."),
    "Peão avançado": (T, "advancedPawn", 2, "Um peão perto da promoção pesa como uma peça a mais: ameaça promover, desvia defensores, sustenta combinações."),
    "En passant": (T, "enPassant", 1, "Captura especial: um peão que avança duas casas e para ao lado de um peão inimigo pode ser capturado como se tivesse avançado só uma — mas apenas no lance seguinte."),
    "Mate do corredor": (M, "backRankMate", 1, "Torre ou dama dão mate na última fila, com o rei preso pelos próprios peões à frente. A defesa preventiva é abrir \"respiro\" (h3/h6) a tempo."),
    "Mate sufocado": (M, "smotheredMate", 2, "O cavalo dá mate num rei cercado por suas próprias peças, sem nenhuma casa de fuga."),
    "Mate de Anastasia": (M, "anastasiaMate", 2, "Cavalo e torre (ou dama): o cavalo corta as fugas e a torre dá mate na coluna da borda, com o rei preso também por um peão próprio."),
    "Mate árabe": (M, "arabianMate", 2, "Torre e cavalo contra o rei no canto: a torre dá mate colada ao rei, protegida pelo cavalo, que também cobre a fuga."),
    "Mate de Boden": (M, "bodenMate", 2, "Dois bispos em diagonais que se cruzam dão mate num rei bloqueado pelas próprias peças — clássico contra o roque grande."),
    "Mate dos dois bispos": (M, "doubleBishopMate", 2, "Dois bispos em diagonais vizinhas dão mate: um dá o xeque e o outro tira as casas de fuga."),
    "Mate de dama colada": (M, "dovetailMate", 2, "A dama, protegida, dá mate colada ao rei, cujas fugas estão bloqueadas pelas próprias peças. O Lichess distingue variantes (dovetail e swallow's tail); a ideia é a mesma."),
    "Mate do gancho": (M, "hookMate", 2, "Torre, cavalo e peão em corrente: a torre dá mate protegida pelo cavalo, que é protegido por um peão, e o rei não tem fuga."),
    "Mate da Ópera": (M, "operaMate", 2, "Torre dá mate na última fila, protegida por um bispo de longe. O nome vem da partida de Morphy na Ópera de Paris (1858)."),
    "Mate de Pillsbury": (M, "pillsburysMate", 2, "A torre dá mate enquanto o bispo, pela diagonal longa, prende o rei."),
    "Mate de Morphy": (M, "morphysMate", 2, "O bispo dá o xeque pela diagonal enquanto a torre, na coluna, prende o rei."),
    "Mate das dragonas": (M, "epauletteMate", 2, "O rei no meio da borda tem as duas casas ao lado ocupadas pelas próprias peças (as \"dragonas\") e leva mate de frente."),
    "Mate do canto": (M, "cornerMate", 1, "Rei preso no canto: torre (ou dama) corta a fuga e o cavalo dá o mate, ou o inverso."),
    "Mate de Vuković": (M, "vukovicMate", 3, "Torre e cavalo: a torre dá o mate apoiada por uma terceira peça, e o cavalo bloqueia as fugas."),
    "Mate do triângulo": (M, "triangleMate", 2, "Dama e torre, na mesma fila ou coluna perto do rei, formam um triângulo do qual ele não escapa."),
    "Mate de Balestra": (M, "balestraMate", 3, "O bispo dá o mate de longe enquanto a dama fecha as casas de fuga."),
    "Mate dos porcos cegos": (M, "blindSwineMate", 2, "Duas torres na sétima fila (os \"porcos\") devoram tudo e dão mate no rei preso na oitava."),
    "Caixa de mate": (M, "killBoxMate", 3, "Torre ao lado do rei, apoiada pela dama, que também fecha as fugas — rei e peças formam uma \"caixa\"."),
}

TREINO = {T: "No Gambito: `z` (puzzles) → tema do Lichess correspondente; o set de Woodpecker **Motivos — exemplos** (`m`) junta os exemplos de todas as notas.",
          M: "No Gambito: `z` → categoria *Mates* → o padrão; e o set de Woodpecker **Motivos — exemplos** (`m`)."}


def sample():
    want = {c: [] for c, (_, th, _, _) in C.items() if th}
    proc = subprocess.Popen(["zstdcat", zst], stdout=subprocess.PIPE, text=True)
    for row in csv.DictReader(proc.stdout):
        if int(row["Popularity"]) < 90 or int(row["NbPlays"]) < 1000:
            continue
        r, themes = int(row["Rating"]), set(row["Themes"].split())
        for c, lst in want.items():
            tipo, th = C[c][0], C[c][1]
            if th in themes and 600 <= r <= (1800 if tipo == M else 1400) and len(lst) < 40:
                lst.append(row)
        if all(len(v) >= 40 for v in want.values()):
            break
    proc.kill()
    return {c: sorted(random.sample(v, min(2, len(v))), key=lambda r: int(r["Rating"])) for c, v in want.items()}


def from_puzzle(row):
    b = chess.Board(row["FEN"])
    moves = row["Moves"].split()
    b.push_uci(moves[0])
    start = b.copy()
    san = []
    for u in moves[1:]:
        m = chess.Move.from_uci(u)
        san.append(b.san(m))
        b.push(m)
    return start, san, f"https://lichess.org/training/{row['PuzzleId']}", f"Lichess {row['PuzzleId']} · rating {row['Rating']}"


def from_weteschnik(n=2):
    out_ = []
    with open(WETESCHNIK) as f:
        while (g := chess.pgn.read_game(f)) and len(out_) < n:
            if g.headers.get("Theme") == "overloading":
                b = g.board()
                san = []
                for m in g.mainline_moves():
                    san.append(b.san(m))
                    b.push(m)
                out_.append((g.board(), san, None, g.headers.get("Title", "Weteschnik")))
    return out_


def board_text(b):
    rows = str(b.unicode(invert_color=False, borders=False, empty_square="·")).split("\n")
    if b.turn == chess.BLACK:
        rows = [r[::-1] for r in rows[::-1]]
        files = "h g f e d c b a"
        ranks = range(1, 9)
    else:
        files = "a b c d e f g h"
        ranks = range(8, 0, -1)
    return "\n".join(f"{n} {r}" for n, r in zip(ranks, rows)) + f"\n  {files}"


out.mkdir(parents=True, exist_ok=True)
ex = sample()
pgn = open(pgn_out, "w")
for nome, (tipo, th, etapa, defin) in C.items():
    exemplos = [from_puzzle(r) for r in ex[nome]] if th else from_weteschnik()
    partes = []
    for k, (b, san, link, fonte) in enumerate(exemplos, 1):
        lado = "Brancas" if b.turn == chess.WHITE else "Pretas"
        sol = " ".join(san)
        partes.append(f"### Exemplo {k} — {lado} jogam\n\n```\n{board_text(b)}\n```\n\n"
                      f"FEN: `{b.fen()}`  \n{('[' + fonte + '](' + link + ')') if link else fonte}\n\n"
                      f"> [!tip]- Solução\n> {sol}\n")
        g = chess.pgn.Game()
        g.setup(b)
        g.headers.update({"Event": f"Motivos — {nome}", "Theme": nome, "Title": f"{nome} · exemplo {k}", "Source": fonte})
        node = g
        for s in san:
            node = node.add_variation(node.board().parse_san(s))
        print(g, file=pgn, end="\n\n")
    tema = f"`{th}`" if th else "— (exemplos do Weteschnik, cap. *Overloading*)"
    (out / f"{nome}.md").write_text(f"""---
area: {tipo}
etapa: {etapa}
tema_lichess: {th or ""}
---

# {nome}

**{tipo}** · [[Cursos/Xadrez/Etapas/{['', 'Etapa 1 — Fundamentos', 'Etapa 2 — Tática sólida e repertório', 'Etapa 3 — Estratégia e cálculo'][etapa]}|Etapa {etapa}]] · tema do Lichess: {tema}

{defin}

## Exemplos

{chr(10).join(partes)}
## Como treinar

{TREINO[tipo]}
""")
pgn.close()
print(len(C), "conceitos")
