"""Notas de conceito de finais, com posições de manual verificadas pelo Stockfish, e um set de drills para o Gambito.

Uso: uv run --with chess python3 -I Ferramentas/xadrez/conceitos-finais.py Cursos/Xadrez/Conceitos finais-conceitos.pgn

Cada posição traz uma afirmação ("brancas jogam e ganham", "pretas jogam: empate"), conferida na tablebase Syzygy do
Lichess (resultado exato, até 7 peças; https://tablebase.lichess.ovh). Acima de 7 peças, o Stockfish (6 s): ganho = mate ou
≥ +5,00; empate = |avaliação| ≤ 0,50 — mas o Stockfish sem tablebase não reconhece fortalezas (o bispo errado dá +1,33).
Posição que falha não entra na nota (o script lista as falhas). A solução mostrada é jogo perfeito da tablebase.
Conceitos sem posição (os que pedem estudo longo) ficam só com definição e o capítulo do Silman/Dvoretsky.
"""
import json
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

import chess
import chess.engine
import chess.pgn

out, pgn_out = Path(sys.argv[1]), sys.argv[2]
W, B = chess.WHITE, chess.BLACK
# nome: (etapa, definição, [(fen, lado que joga a tarefa, "win"/"draw", legenda)], onde estudar)
C = {
    "Mate com dama": (1, "Dama e rei contra o rei sozinho: a dama encurrala o rei na borda (andando como um cavalo à frente dele, a \"caixa\" que encolhe), e o rei vem ajudar para o mate. Cuidado com o afogamento quando o rei inimigo fica sem casas e não está em xeque.",
        [("8/8/8/4k3/8/8/8/K6Q w - - 0 1", W, "win", "Brancas jogam e dão mate")], "Silman, Parte 1 · Gambito `g` → Finais clássicos"),
    "Mate com torre": (1, "Torre e rei contra o rei sozinho: a torre corta o rei numa faixa do tabuleiro e o rei próprio ganha a oposição para empurrá-lo até a borda. Mais lento que o da dama — e é obrigatório saber.",
        [("8/8/8/4k3/8/8/8/K6R w - - 0 1", W, "win", "Brancas jogam e dão mate")], "Silman, Parte 1 · Gambito `g` → Finais clássicos"),
    "Regra do quadrado": (1, "Para saber se o rei alcança um peão passado sem ajuda: imagine o quadrado com um lado indo do peão até a casa de promoção. Se o rei entra no quadrado (na sua vez de jogar), alcança o peão; se não, o peão promove.",
        [("8/8/8/p7/8/5K2/8/7k w - - 0 1", W, "draw", "Brancas jogam: o rei entra no quadrado e alcança o peão (empate)"),
         ("8/8/8/p7/8/5K2/8/7k b - - 0 1", B, "win", "Pretas jogam: o peão anda e o rei fica fora do quadrado (pretas ganham)")], "Silman, Parte 1"),
    "Oposição": (1, "Os dois reis frente a frente, com uma casa entre eles: quem *não* tem a vez de jogar tem a oposição, porque o outro é obrigado a ceder espaço. É a chave dos finais de rei e peão.",
        [("8/4k3/8/4K3/4P3/8/8/8 w - - 0 1", W, "draw", "Brancas jogam: as pretas têm a oposição (empate)"),
         ("8/4k3/8/4K3/4P3/8/8/8 b - - 0 1", W, "win", "Pretas jogam: as brancas têm a oposição (brancas ganham)")], "Silman, Partes 1–2"),
    "Casas-chave": (2, "Num final de rei e peão, as casas-chave são as casas que, se o rei do lado mais forte as ocupar, garantem a promoção — esteja o rei inimigo onde estiver. Para um peão que ainda não passou da metade do tabuleiro, são as três casas duas filas à frente dele.",
        [("8/8/8/3K4/4P3/8/4k3/8 w - - 0 1", W, "win", "Brancas jogam: o rei já está numa casa-chave do peão (brancas ganham)")], "Silman, Partes 2–3"),
    "Peão passado afastado": (3, "Um peão passado longe da ação atrai o rei inimigo para longe; enquanto ele vai buscá-lo, o rei do outro lado come os peões que ficaram. Por isso um peão passado afastado costuma decidir finais de rei e peões.",
        [("8/5pk1/8/P7/8/8/5PK1/8 w - - 0 1", W, "win", "Brancas jogam e ganham: o peão de a desvia o rei preto")], "Silman, Parte 3"),
    "Zugzwang": (2, "Situação em que qualquer lance piora a própria posição — o lado que tem de jogar preferiria passar a vez. Decide muitos finais de rei e peões (a oposição é um caso de zugzwang).",
        [("8/4k3/8/4K3/4P3/8/8/8 b - - 0 1", W, "win", "Pretas jogam e, em zugzwang, perdem (é a mesma posição da [[Oposição]])")], "Silman, Partes 2–4"),
    "Bispo errado": (3, "Bispo e peão de torre (a ou h) não ganham se o bispo não controla a casa de promoção e o rei inimigo chega ao canto: é empate, apesar da peça a mais.",
        [("7k/8/8/6KP/8/8/8/5B2 w - - 0 1", W, "draw", "Brancas jogam: o bispo é de casas brancas e h8 é preta — empate")], "Silman, Parte 3"),
    "Lucena": (2, "A posição ganhadora clássica de torre e peão contra torre, com o peão na sétima e o rei à frente dele. O método é \"construir a ponte\": levar a torre à quarta fila para proteger o rei dos xeques laterais.",
        [("1K1k4/1P6/8/8/8/8/r7/5R2 w - - 0 1", W, "win", "Brancas jogam e ganham (construir a ponte)")], "Silman, Parte 4 · Gambito `g` → Finais clássicos"),
    "Philidor": (2, "A defesa clássica de torre contra torre e peão: a torre do defensor fica na sexta fila (a terceira, do ponto de vista dele) até o peão avançar; aí vai para trás e dá xeques por trás. Empate.",
        [("4k3/8/r7/3KP3/8/8/8/1R6 b - - 0 1", B, "draw", "Pretas jogam e empatam (torre na sexta fila)")], "Silman, Parte 4 · Gambito `g` → Finais clássicos"),
    "Dama contra peão na sétima": (3, "Dama contra um peão na sétima apoiado pelo rei: contra peão central ou de cavalo, a dama ganha (aproxima o rei com xeques); contra peão de torre ou de bispo, o defensor tem truques de afogamento e o normal é empate.",
        [("K7/8/8/8/8/8/3pk3/7Q w - - 0 1", W, "win", "Peão de dama: brancas jogam e ganham"),
         ("K7/8/8/8/8/8/pk6/7Q w - - 0 1", W, "draw", "Peão de torre: brancas jogam, mas é empate")], "Silman, Parte 5"),
    "Rei ativo": (2, "No final o rei deixa de ser alvo e vira peça de ataque: centralizá-lo cedo costuma valer mais que um peão. \"O rei é uma peça forte — use-o!\" é uma das regras de Silman e de Capablanca.",
        [], "Capablanca, *Chess Fundamentals*, parte I; Silman, Partes 2–3"),
    "Triangulação": (3, "Manobra do rei em três casas para \"perder um tempo\" e passar a vez ao adversário, colocando-o em zugzwang quando a posição se repete com ele para jogar.",
        [], "Silman, Parte 3; Dvoretsky's Endgame Manual, cap. 1"),
    "Casas correspondentes": (4, "Generalização da oposição: pares de casas em que, se o rei de um lado está numa, o outro rei precisa estar na correspondente para não perder. Ferramenta para finais de rei e peões complexos.",
        [], "Dvoretsky's Endgame Manual, cap. 1"),
    "Vancura": (4, "Defesa contra torre e peão de torre: a torre defensora ataca o peão *de lado*, pela fila, e o mantém sob ataque — o rei atacante não consegue proteger o peão e sair da frente ao mesmo tempo. Empate.",
        [], "Dvoretsky's Endgame Manual; Silman, Parte 6"),
    "Lado curto e lado longo": (3, "Em finais de torre, o defensor deve levar o rei para o lado *curto* (o de menos colunas até a borda) e deixar o lado *longo* para a torre dar xeques laterais de longe.",
        [], "Silman, Parte 5; de la Villa, *100 Endgames*"),
    "Fortaleza": (4, "Posição em que o lado mais fraco, mesmo com menos material, monta uma defesa que não pode ser rompida — o bispo errado é um exemplo de fortaleza.",
        [], "Dvoretsky's Endgame Manual; Müller & Lamprecht"),
}


def tablebase(fen):
    with urllib.request.urlopen("https://tablebase.lichess.ovh/standard?" + urllib.parse.urlencode({"fen": fen}), timeout=30) as r:
        time.sleep(0.5)   # be gentle with the public API
        return json.load(r)


def verdict(engine, fen, side, goal):
    b = chess.Board(fen)
    if len(b.piece_map()) <= 7:
        cat = tablebase(fen)["category"]   # from the side to move's point of view
        want = goal if b.turn == side else {"win": "loss", "draw": "draw"}[goal]
        pv = []
        while len(pv) < 10 and not b.is_game_over():
            best = tablebase(b.fen())["moves"][0]["uci"]
            m = chess.Move.from_uci(best)
            pv.append(b.san(m))
            b.push(m)
        return cat == want, f"tablebase: {cat} (para quem joga)", pv
    info = engine.analyse(b, chess.engine.Limit(time=6))
    score = info["score"].pov(side)
    cp = score.score(mate_score=100000)
    ok = (cp is not None and cp >= 500 and (not score.is_mate() or score.mate() > 0)) if goal == "win" else abs(cp or 0) <= 50
    pv = []
    for m in info.get("pv", [])[:8]:
        pv.append(b.san(m))
        b.push(m)
    return ok, score, pv


def board_text(b, side):
    rows = str(b.unicode(borders=False, empty_square="·")).split("\n")
    files, ranks = "a b c d e f g h", range(8, 0, -1)
    if side == B:
        rows, files, ranks = [r[::-1] for r in rows[::-1]], "h g f e d c b a", range(1, 9)
    return "\n".join(f"{n} {r}" for n, r in zip(ranks, rows)) + f"\n  {files}"


ETAPAS = ["", "Etapa 1 — Fundamentos", "Etapa 2 — Tática sólida e repertório", "Etapa 3 — Estratégia e cálculo", "Etapa 4 — Expert"]
out.mkdir(parents=True, exist_ok=True)
falhas, pgn = [], open(pgn_out, "w")
with chess.engine.SimpleEngine.popen_uci("stockfish") as engine:
    for nome, (etapa, defin, posicoes, onde) in C.items():
        partes = []
        for k, (fen, side, goal, legenda) in enumerate(posicoes, 1):
            ok, score, pv = verdict(engine, fen, side, goal)
            if not ok:
                falhas.append((nome, fen, goal, str(score)))
                continue
            b = chess.Board(fen)
            partes.append(f"### {legenda}\n\n```\n{board_text(b, side)}\n```\n\nFEN: `{fen}` · {score}\n\n"
                          f"> [!tip]- Jogo perfeito (primeiros lances)\n> {' '.join(pv)}\n")
            g = chess.pgn.Game()
            g.setup(b)
            g.headers.update({"Title": f"{nome} · {legenda}", "Side": "white" if side == W else "black", "Goal": goal,
                              "Moves": "50", "Event": "Finais — conceitos"})
            print(g, file=pgn, end="\n\n")
        corpo = "\n".join(partes) if partes else "*Sem posição aqui: o conceito pede o estudo da seção indicada abaixo, com várias posições.*\n"
        (out / f"{nome}.md").write_text(f"""---
area: Final
etapa: {etapa}
---

# {nome}

**Final** · [[Cursos/Xadrez/Etapas/{ETAPAS[etapa]}|Etapa {etapa}]]

{defin}

## Posições

{corpo}
## Onde estudar

{onde}. As posições desta nota estão no set de drills **Finais — conceitos** (Gambito `g`): jogue a tarefa contra o Stockfish.
""")
pgn.close()
print(len(C), "conceitos;", "falhas:", falhas or "nenhuma")
