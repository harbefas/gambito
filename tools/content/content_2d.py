"""Hand-written Portuguese content of phase 2d (strategy, openings, repertoire plans, practical play). Data only; build_2d.py turns it into lessons.

Textbook meanings, kept conservative. Where a lesson uses a computed criterion (so exercises can be verified), the criterion is written in the
definition itself, and strategy_features.py computes exactly that. Piece letters in the Portuguese texts: R rei, D dama, T torre, B bispo, C cavalo.
"""

STUDY_STRATEGY = "Onde estudar: Silman, How to Reassess Your Chess (desequilíbrios); Chernev, Logical Chess; Yusupov, Build Up Your Chess."

# id, name, stage, computed kind (exercise pool) or None, definition
STRATEGY = [
    ("peao-isolado", "Peão isolado", 2, "isolated",
     "Peão isolado é um peão que não tem peões amigos nas colunas vizinhas. Nenhum peão pode defendê-lo: só as peças. A casa à frente dele é um bom posto para as peças do adversário. Em troca, o dono do peão costuma ter peças ativas e colunas abertas."),
    ("peao-dobrado", "Peões dobrados", 2, "doubled",
     "Peões dobrados são dois peões do mesmo lado na mesma coluna. Em geral são uma fraqueza: um não defende o outro, juntos controlam menos casas e um bloqueia o outro. Às vezes compensam, por exemplo abrindo uma coluna para as torres."),
    ("peao-passado", "Peão passado", 2, "passed",
     "Peão passado é um peão sem peões adversários à frente dele, nem na sua coluna nem nas colunas vizinhas. Só as peças do adversário podem detê-lo. Ele ameaça promover e prende peças para vigiá-lo; quanto mais avançado e mais bem apoiado, mais forte."),
    ("coluna-aberta", "Coluna aberta e semiaberta", 2, "file",
     "Coluna aberta é uma coluna sem nenhum peão. Coluna semiaberta (para um lado) é a que não tem peões desse lado, mas tem peão adversário: a torre pressiona esse peão. As torres precisam de colunas abertas para entrar no campo inimigo."),
    ("setima-fileira", "Torre na sétima", 2, "rook7",
     "A sétima fileira é a segunda fileira do adversário (a 7ª para as Brancas, a 2ª para as Pretas). Uma torre ali ataca os peões que ainda estão em casa e confina o rei na última fileira; duas torres na sétima costumam ser decisivas."),
    ("casa-fraca", "Casa fraca", 3, None,
     "Casa fraca é uma casa que nenhum peão seu poderá defender de novo, porque os peões das colunas vizinhas já avançaram ou não existem. As peças adversárias podem se instalar ali sem serem expulsas por peões. A fraqueza vale pela casa, não pelo peão."),
    ("posto-avancado", "Posto avançado", 3, "outpost",
     "Posto avançado é uma casa no campo adversário (nos exercícios, a 5ª ou a 6ª fileira) defendida por um peão seu e que nenhum peão adversário pode atacar, agora ou depois. Um cavalo num posto assim é muito forte: não pode ser expulso por peões."),
    ("peao-atrasado", "Peão atrasado", 3, "backward",
     "Peão atrasado é um peão que ficou para trás dos peões amigos das colunas vizinhas e não pode avançar com segurança, porque a casa à frente dele é controlada por um peão adversário (nos exercícios: o peão tem vizinhos, nenhum à altura dele ou atrás, e a casa à frente está vazia e atacada por peão). Ele costuma ficar numa coluna semiaberta do adversário, e a casa à frente dele vira uma casa fraca."),
    ("peoes-pendentes", "Peões pendentes", 3, "hanging",
     "Peões pendentes são dois peões vizinhos, em geral c e d, avançados (nos exercícios, na 4ª ou 5ª fileira), sem peões amigos nas colunas ao lado. Dão espaço e atividade, mas são alvos se forem bloqueados; o lado que os tem procura avançá-los em bom momento para liberar o jogo."),
    ("bom-e-mau-bispo", "Bom e mau bispo", 3, "bishop-state",
     "Um bispo é ruim quando os peões do próprio lado ficam nas casas da sua cor e tiram a mobilidade dele. Critério usado nos exercícios: bispo ruim = pelo menos 4 peões seus na cor do bispo e mais deles nessa cor do que na outra; bispo bom = no máximo 2 peões seus na cor dele. É uma regra prática: o que decide de fato é a mobilidade."),
    ("par-de-bispos", "Par de bispos", 3, "bishop-pair",
     "Ter o par de bispos é ter os dois bispos quando o adversário não os tem. Os dois bispos cobrem casas das duas cores e ganham força com o jogo aberto e peões nas duas alas. É uma pequena vantagem duradoura, que costuma ser avaliada em algo como meio peão."),
    ("maioria-de-peoes", "Maioria de peões", 3, "majority",
     "Maioria de peões é ter mais peões que o adversário em uma ala: a ala da dama (colunas a–d) ou a ala do rei (colunas e–h). Avançando a maioria e trocando peões, o lado dela pode criar um peão passado."),
    ("ataque-de-minoria", "Ataque de minoria", 3, "minority",
     "No ataque de minoria, o lado com menos peões numa ala os avança contra a maioria adversária, por exemplo b4-b5 com dois peões contra três na ala da dama (nos exercícios: colunas a–c, com um peão a menos). O objetivo é trocar peões e deixar um peão adversário atrasado ou isolado."),
    ("espaco", "Espaço", 3, None,
     "Ter espaço é controlar mais casas, principalmente no campo adversário, em geral com peões avançados. As peças ganham mobilidade e a defesa do rival fica apertada. Quem tem menos espaço costuma querer trocar peças; quem tem mais, evita trocas."),
    ("vantagem-de-desenvolvimento", "Vantagem de desenvolvimento", 3, "dev-lead",
     "Vantagem de desenvolvimento é ter mais peças em jogo do que o adversário (nos exercícios, conta-se quantos cavalos e bispos ainda estão nas casas iniciais). É uma vantagem temporária: aproveite abrindo o centro e atacando antes que o rival se organize, senão ela some."),
    ("profilaxia", "Profilaxia", 3, None,
     "Profilaxia é impedir o plano ou o lance do adversário antes de agir. A pergunta é: o que o meu adversário quer jogar agora? Se a resposta o incomoda, o seu lance deve evitá-lo, de preferência melhorando a sua posição ao mesmo tempo."),
    ("melhorar-a-pior-peca", "Melhorar a pior peça", 3, None,
     "Quando não há tática nem plano claro, procure a sua peça pior colocada, a que menos faz, e leve-a para uma casa melhor. Repetir isso é um jeito simples de melhorar a posição sem criar fraquezas."),
    ("duas-fraquezas", "Duas fraquezas", 3, None,
     "Uma fraqueza só costuma ser defendida. O princípio das duas fraquezas diz que o ataque a uma fraqueza obriga as peças adversárias a se fixarem nela; então se cria uma segunda, em outra parte do tabuleiro, e a defesa não dá conta das duas."),
    ("sem-pressa", "Não se apresse", 3, None,
     "Quando a posição é boa e não há ameaça, não se apresse. Melhore as peças, tire as chances do adversário, e só então faça o lance decisivo. Pressa costuma significar um lance que cria fraquezas ou dá ao rival um contrajogo."),
    ("rei-ativo-meio-jogo", "O rei na passagem para o final", 3, None,
     "Quando as damas saem e poucas peças restam, o rei deixa de ser alvo e passa a ser uma peça de ataque e defesa. Leve-o ao centro e para onde estão os peões. Antes disso, verifique que não há mais ameaças de mate ao seu rei."),
]

# hand-written choices (no board) of the concepts without a computed exercise: id -> [(prompt, options, answer, explanation)]; option 0 is the answer, the build shuffles
HAND = {
    "casa-fraca": [
        ("As Brancas já não têm os peões d e f. Qual casa fica fraca para elas, por nenhum peão poder defendê-la?",
         ["A casa e3", "A casa e1", "A casa a1"],
         "Sem os peões d e f, nenhum peão branco controla a casa e3. Uma casa que nenhum peão seu pode defender é uma casa fraca."),
        ("O que torna uma casa fraca, e não só um peão fraco?",
         ["Nenhum peão seu pode voltar a defender a casa", "Ela está perto do rei", "Ela está na borda do tabuleiro"],
         "A fraqueza da casa vem de ela não poder mais ser defendida por peões; o peão que a defendia saiu de lá ou foi trocado."),
    ],
    "espaco": [
        ("Qual lado costuma querer trocar peças?",
         ["O lado com menos espaço, para ganhar mobilidade", "O lado com mais espaço", "Nenhum dos dois: trocas não mudam nada"],
         "Com pouco espaço, as peças se atrapalham. As trocas aliviam a pressão. O lado com mais espaço prefere manter as peças no tabuleiro."),
        ("Como se ganha espaço, em geral?",
         ["Avançando peões que o adversário não consegue desafiar", "Movendo o rei para o centro no meio-jogo", "Trocando todas as peças menores"],
         "Peões avançados controlam casas no campo adversário. O avanço só vale se os peões forem sustentados; senão viram alvo."),
    ],
    "profilaxia": [
        ("Qual pergunta resume o pensamento profilático?",
         ["O que o meu adversário quer jogar agora?", "Qual é o lance mais forte para o meu ataque?", "Que peças posso trocar?"],
         "A profilaxia olha primeiro para o plano do rival e o previne, de preferência com um lance que também melhora a sua posição."),
        ("Você vê que o adversário quer pôr um cavalo numa boa casa de ataque. O que é profilaxia?",
         ["Tirar ou cobrir essa casa antes, por exemplo com um peão", "Ignorar e atacar do outro lado", "Dar um xeque para ganhar tempo"],
         "Prevenir o lance antes de ele ser jogado é mais barato do que reagir depois."),
    ],
    "melhorar-a-pior-peca": [
        ("Não há tática nem plano claro. Qual é um bom método?",
         ["Achar a peça pior colocada e levá-la a uma casa melhor", "Mover um peão qualquer para esperar", "Trocar as damas"],
         "A peça que menos faz é a que mais ganha com uma boa casa. O lance não costuma criar fraquezas."),
        ("Qual destas peças é a primeira candidata a melhorar?",
         ["Uma torre atrás de peões, sem coluna aberta", "Um cavalo central bem apoiado", "Uma dama que domina uma diagonal aberta"],
         "A torre fechada atrás dos peões não participa do jogo; as outras duas já estão bem colocadas."),
    ],
    "duas-fraquezas": [
        ("Você ataca com sucesso uma fraqueza do adversário, mas ele a defende. O que o princípio das duas fraquezas sugere?",
         ["Criar uma segunda fraqueza, em outra ala, para sobrecarregar a defesa", "Trocar todas as peças e aceitar o empate", "Repetir o ataque à mesma fraqueza"],
         "Quando as peças adversárias estão presas a uma fraqueza, o ataque a uma segunda, distante, costuma vencer: elas não chegam a tempo."),
        ("Por que duas fraquezas distantes são melhores que duas vizinhas?",
         ["As peças do adversário precisam correr de uma para a outra", "Os peões ficam mais baratos", "O rei fica mais seguro"],
         "Defender dois pontos longe um do outro obriga a defesa a se dividir."),
    ],
    "sem-pressa": [
        ("Você tem vantagem e o adversário não ameaça nada. O que fazer?",
         ["Melhorar as peças e tirar as chances dele antes do lance decisivo", "Jogar logo o lance que parece mais forte", "Oferecer empate"],
         "Sem ameaças, há tempo. Um lance a mais de preparação costuma garantir a vantagem; a pressa pode abrir o jogo ao rival."),
        ("Qual é o risco de apressar um ataque sem preparação?",
         ["Criar fraquezas e dar contrajogo", "Gastar tempo no relógio", "Perder o direito de roque"],
         "Um lance precipitado costuma ceder uma casa, uma coluna ou um tempo ao rival."),
    ],
    "rei-ativo-meio-jogo": [
        ("Quando as damas saem do tabuleiro, o que costuma mudar para o rei?",
         ["Ele passa a ser uma peça ativa, que deve ir ao centro", "Ele deve ficar na casa do roque", "Nada muda"],
         "Sem damas, o risco de mate cai muito e o rei ajuda a atacar e a defender peões."),
        ("Antes de levar o rei ao centro, o que você verifica?",
         ["Que o adversário não tem mais ameaças perigosas ao rei", "Que o rei não passa por casa escura", "Que todos os peões ainda estão em casa"],
         "A atividade do rei só é boa quando o ataque rival já acabou: damas e peças pesadas fora do jogo, sem xeques perigosos."),
    ],
}

# ---- openings (stage 1) ----
OPEN_CONCEPTS = [
    ("principios-da-abertura", "Princípios da abertura", 1,
     "Na abertura, três ideias guiam quase todos os lances: ocupar ou controlar o centro com peões e peças, desenvolver cavalos e bispos rapidamente (sem mover a mesma peça duas vezes sem motivo) e pôr o rei em segurança, em geral com o roque. A dama não precisa sair cedo."),
    ("familias-de-aberturas", "Famílias de aberturas", 1,
     "As aberturas costumam ser agrupadas pelo primeiro lance e pela resposta. Jogos abertos: 1.e4 e5. Jogos semiabertos: 1.e4 com outra resposta (Siciliana, Francesa, Caro-Kann). Jogos fechados: 1.d4 d5. Jogos semifechados: 1.d4 com outra resposta, como as defesas Índias. Gambitos oferecem um peão por desenvolvimento ou iniciativa. Alguns autores agrupam de outro jeito."),
    ("armadilhas-da-abertura", "Armadilhas da abertura", 1,
     "Armadilha é um lance de aparência natural que perde material ou o jogo contra uma resposta precisa. Conhecer as mais comuns serve para dois fins: não cair nelas e punir quem cai. Nenhuma armadilha vale como estratégia: contra o lance certo, a posição costuma ficar igual ou pior para quem a armou."),
]
# id -> [(SAN moves from the start or None, prompt, options (option 0 is the answer), explanation)]
OPEN_STEPS = {
    "principios-da-abertura": [
        ("e4 e5 Nf3 Nc6 Bc4 Bc5", "Que ideia as Brancas costumam seguir aqui, depois de dois lances de cada lado?",
         ["Roquear e preparar c3 e d4 no centro", "Mover o mesmo bispo de novo sem motivo", "Trocar as damas cedo"],
         "Peças desenvolvidas, centro disputado: falta o roque e a ruptura no centro, por exemplo c3 e d4."),
        ("e4 e5 Qh5", "As Brancas abrem com 2.Dh5. Por que isso não é recomendado?",
         ["A dama sai cedo e vira alvo de ataques que dão tempo ao adversário", "A dama não pode se mover tão cedo", "Ela deixa o rei em xeque"],
         "A dama exposta é atacada por peças menores (por exemplo ...Cc6 e ...Cf6); cada ataque rende um tempo ao adversário."),
        (None, "Qual é o objetivo do roque na abertura?",
         ["Pôr o rei em segurança e levar a torre para o jogo", "Ganhar um peão", "Evitar o desenvolvimento do cavalo"],
         "O roque tira o rei do centro e liga as torres."),
    ],
    "familias-de-aberturas": [
        ("e4 e5 Nf3 Nc6 Bb5", "Esta é a Ruy Lopez. A que família pertence?",
         ["Jogo aberto (1.e4 e5)", "Jogo semiaberto", "Jogo fechado"], "1.e4 e5 define os jogos abertos."),
        ("e4 c5", "A Defesa Siciliana (1.e4 c5) pertence a que família?",
         ["Jogo semiaberto", "Jogo aberto", "Gambito"], "1.e4 com resposta diferente de e5 é um jogo semiaberto."),
        ("d4 d5 c4 e6", "Gambito da Dama Recusado (1.d4 d5 2.c4 e6). Família?",
         ["Jogo fechado (1.d4 d5)", "Jogo aberto", "Jogo semiaberto"], "1.d4 d5 define os jogos fechados."),
        ("d4 Nf6 c4 g6 Nc3 Bg7", "Defesa Índia do Rei. Família?",
         ["Jogo semifechado (1.d4 sem ...d5): defesa Índia", "Jogo aberto", "Gambito"],
         "As defesas Índias respondem a 1.d4 com ...Cf6 em vez de ...d5 e controlam o centro à distância."),
        ("e4 e5 f4", "Gambito do Rei (1.e4 e5 2.f4). O que é um gambito?",
         ["Uma abertura em que se oferece um peão por desenvolvimento ou iniciativa", "Uma abertura sem peões no centro", "Uma defesa com ...d6 e ...e5"],
         "O gambito dá material em troca de tempo, iniciativa ou espaço."),
    ],
}

# Traps: (id, title, side = the solver, SAN moves from the start, the solver's line (solver first, replies in between), prompt, explanation).
# build_2d.py checks the line with python-chess and Stockfish (the trap move loses at least 250 cp; the solver's line is within 50 cp of the best).
TRAPS = [
    ("legal", "Armadilha de Légal", "white", "e4 e5 Nf3 d6 Bc4 Bg4 Nc3 g6", ["Nxe5", "Bxd1", "Bxf7+", "Ke7", "Nd5#"],
     "Brancas jogam. O bispo preto crava o cavalo de f3 contra a dama. Há um sacrifício forte.",
     "Armadilha de Légal: 5.Cxe5! Se 5...Bxd1?, 6.Bxf7+ Re7 7.Cd5#. As Pretas não deveriam tomar a dama."),
    ("elefante", "Armadilha do Elefante", "black", "d4 d5 c4 e6 Nc3 Nf6 Bg5 Nbd7 cxd5 exd5 Nxd5", ["Nxd5", "Bxd8", "Bb4+", "Qd2", "Bxd2+", "Kxd2", "Kxd8"],
     "Pretas jogam. As Brancas tomaram o peão d5 com o cavalo.",
     "Armadilha do Elefante: 6...Cxd5! 7.Bxd8 Bb4+ 8.Dd2 Bxd2+ 9.Rxd2 Rxd8, e as Pretas ficam uma peça à frente."),
    ("scholar-defesa", "Defesa contra o mate do pastor", "black", "e4 e5 Bc4 Nc6 Qh5", ["g6"],
     "Pretas jogam. As Brancas ameaçam Dxf7#.",
     "Depois de 3.Dh5, o lance 3...Cf6?? perde para 4.Dxf7#. Defendem 3...g6 (que ainda ataca a dama) e 3...De7."),
    ("caro-kann-cavalo", "Armadilha da Caro-Kann (Cd6#)", "white", "e4 c6 d4 d5 Nc3 dxe4 Nxe4 Nd7", ["Qe2", "Ngf6", "Nd6#"],
     "Brancas jogam. Um lance de dama prepara uma armadilha clássica da Caro-Kann.",
     "5.De2! Se 5...Cgf6?? (o cavalo de g8), 6.Cd6#: o cavalo de d7 fecha a dama preta, o peão e7 fecha o bispo e o rei não tem casa."),
    ("noah", "Arca de Noé (Ruy Lopez)", "black", "e4 e5 Nf3 Nc6 Bb5 a6 Ba4 d6 d4 b5 Bb3 Nxd4 Nxd4 exd4 Qxd4", ["c5", "Qd5", "Be6", "Qc6+", "Bd7", "Qd5", "c4"],
     "Pretas jogam. As Brancas tomaram o peão d4 com a dama.",
     "Arca de Noé: 8...c5! expulsa a dama e depois ...c4 prende o bispo de b3, que fica sem casa de retirada."),
]

# ---- repertoire plans (hand-written, one per tree id in repertoire.json) ----
PLANS = {
    "ruy-lopez": "Ruy Lopez (1.e4 e5 2.Cf3 Cc6 3.Bb5). O bispo pressiona o cavalo que defende o peão e5. O plano típico das Brancas é roquear, preparar c3 e d4 para formar o centro e, quando preciso, recuar o bispo para c2 ou b3. As Pretas respondem de formas diferentes (3...a6, 3...Cf6, 3...Bc5): em todas, o jogo gira em torno do centro e5 e d4.",
    "siciliana-alapin": "Siciliana Alapin (1.e4 c5 2.c3). O lance c3 prepara d4 e forma um centro de peões, evitando as variantes abertas da Siciliana. As respostas principais são 2...Cf6 (então 3.e5 Cd5 4.d4) e 2...d5 (3.exd5 Dxd5 4.d4). O plano é desenvolver as peças, roquear e jogar com o centro.",
    "francesa-avanco": "Francesa, Variante do Avanço (1.e4 e6 2.d4 d5 3.e5). As Brancas ganham espaço; o bispo de casas claras das Pretas fica atrás da cadeia de peões, o problema típico delas. As Pretas atacam a base da cadeia com ...c5 e ...Cc6. As Brancas defendem d4 e usam o espaço no lado do rei. O jogo é posicional: cuide do peão d4.",
    "caro-kann-avanco": "Caro-Kann, Variante do Avanço (1.e4 c6 2.d4 d5 3.e5). As Brancas ganham espaço. As Pretas, em geral, tiram o bispo de casas claras antes de ...e6 (3...Bf5) e atacam o centro com ...c5. Plano das Brancas: desenvolver, roquear e usar o espaço; das Pretas: minar d4 e achar contrajogo.",
    "caro-kann": "Caro-Kann com as Pretas (1.e4 c6). A ideia é ...d5 com apoio do peão c6 e sem prender o bispo de casas claras. Depois das trocas no centro, o jogo costuma ser sólido e posicional: peças desenvolvidas (o bispo c8 antes de ...e6), estrutura sem fraquezas e contrajogo no centro com ...c5.",
    "india-do-rei": "Índia do Rei com as Pretas (1.d4 Cf6 ... g6, Bg7, d6, O-O). As Pretas deixam as Brancas ocuparem o centro e o atacam depois, em geral com ...e5 ou ...c5. Plano típico: ...Bg7, ...d6, roque curto e ...e5; com o centro fechado, avançar os peões no lado do rei (...f5, ...g5).",
}

# ---- practical play (stage 2): id, name, stage, definition, [(prompt, options (0 = answer), explanation)] ----
PRACTICAL = [
    ("gestao-de-tempo", "Gestão de tempo", 2,
     "Gestão de tempo é decidir onde gastar os minutos da partida. Gaste tempo nas posições críticas (lances com mais de uma boa ideia, ou táticas), jogue rápido nos lances forçados e na abertura que você conhece, e guarde uma reserva para o fim. Evite entrar em apuros de tempo numa posição boa.",
     [("Em que tipo de lance vale gastar mais tempo?", ["Nas posições críticas, com ideias que mudam o jogo", "Nos lances de abertura que você já conhece", "Nos lances obrigatórios, como uma recaptura única"],
       "Os minutos têm mais valor nos pontos em que a decisão muda a partida. Lances forçados e teoria conhecida pedem pouco tempo."),
      ("Você está com muito menos tempo que o adversário, em posição boa. O que fazer?", ["Simplificar e escolher lances claros, sem calcular tudo", "Calcular cada variante até o fim", "Oferecer empate"],
       "Com o tempo curto, vale reduzir o risco: lances simples e claros. Uma posição boa se joga rápido se o plano for claro."),
      ("Antes de cada lance, o que ajuda a evitar erros de tempo apertado?", ["Olhar a ameaça do adversário e conferir se o lance não deixa peça sem defesa", "Jogar o primeiro lance que vier à cabeça", "Pensar só no seu ataque"],
       "Uma checagem curta de ameaças e peças soltas evita a maior parte das gafes."),
      ("A abertura que você conhece bem chegou ao fim da teoria. Qual é o uso melhor do relógio?", ["Parar e pensar na posição nova", "Continuar rápido para não perder tempo", "Trocar as damas imediatamente"],
       "Quando a teoria acaba, a posição passa a ser nova: é o momento de gastar tempo e escolher um plano.")]),
    ("defender-posicao-pior", "Defender uma posição pior", 2,
     "Numa posição pior, o objetivo é tornar a vitória difícil: troque as peças atacantes, elimine as ameaças, evite criar novas fraquezas e procure um contrajogo ou uma fortaleza. Não desista e não se jogue em ataques sem base. Faça perguntas: o que ameaça agora? Qual peça posso trocar?",
     [("Você está pior e o adversário tem uma peça muito ativa. O que é uma boa ideia?", ["Trocar essa peça, se possível", "Ignorar e atacar do outro lado", "Deixar o rei no centro"],
       "Trocar a peça mais ativa tira o ataque do rival. Na defesa, as trocas em geral ajudam quem está pior."),
      ("O que evitar ao defender?", ["Criar novas fraquezas com lances desnecessários de peão", "Procurar uma fortaleza", "Fazer perguntas ao adversário"],
       "Cada avanço de peão cria casas fracas. O defensor deve evitar esses lances, a não ser que tenham um propósito."),
      ("Qual é a atitude mais útil quando se está pior?", ["Procurar o lance mais resistente a cada vez, sem desistir", "Tentar um sacrifício duvidoso para acabar logo", "Aceitar a derrota e jogar rápido"],
       "A maioria das posições piores não está perdida. Quem resiste tem chances de o adversário errar ou de achar um empate."),
      ("Qual é o objetivo de um contrajogo na defesa?", ["Obrigar o adversário a se preocupar com ameaças suas", "Trocar peças para chegar ao final", "Repetir lances até o relógio acabar"],
       "O contrajogo tira iniciativa: o adversário não pode só atacar se também precisa se defender.")]),
    ("recursos-e-armadilhas", "Recursos e armadilhas práticas", 2,
     "Recurso prático é um lance que cria o maior problema para o adversário, mesmo se não for o melhor objetivamente: uma ameaça, um xeque perpétuo, uma armadilha. Use quando a posição está pior. Escolha entre as defesas razoáveis a mais difícil de enfrentar, e nunca um lance que perde sem chance de volta.",
     [("A posição está pior. Qual critério ajuda a escolher entre dois lances defensáveis?", ["O lance que cria mais problemas ao adversário", "O lance que perde mais rápido", "O lance mais simples sem riscos"],
       "Entre alternativas de valor parecido, escolha a que exige respostas precisas do adversário."),
      ("O que é um recurso prático?", ["Um lance que complica o jogo e dá chance de erro do adversário", "Uma troca de damas para empatar", "Um lance de abertura"],
       "A ideia é criar dificuldades concretas, como uma ameaça de xeque perpétuo ou de mate."),
      ("Quando NÃO vale uma armadilha?", ["Quando perde por força se o adversário achar a resposta natural", "Quando a posição já está pior", "Quando o relógio está curto"],
       "Armadilha que não tem plano B e perde sem chance contra a boa resposta é uma aposta ruim; use só quando o risco é pequeno ou a posição já está difícil.")]),
    ("tilt", "Tilt e equilíbrio emocional", 2,
     "Tilt é jogar pior por causa da emoção: raiva de uma derrota, pressa para recuperar pontos, medo de errar. Sinais: lances rápidos demais, ignorar ameaças, jogar sem plano. Remédios simples: parar depois de duas ou três derrotas seguidas, fazer uma pausa, e voltar ao básico (ameaças, peças soltas, plano).",
     [("Duas derrotas seguidas e a vontade de jogar de novo para se recuperar. O que fazer?", ["Fazer uma pausa antes de continuar", "Jogar mais rápido para recuperar", "Mudar de abertura na hora"],
       "A vontade de recuperar logo é um sinal clássico de tilt; uma pausa curta costuma ajudar mais que mais partidas."),
      ("Qual destes é um sinal de tilt?", ["Jogar lances rapidamente sem checar ameaças", "Gastar tempo numa posição crítica", "Rever a partida depois"],
       "Pressa e falta de checagem mostram que a emoção está guiando o jogo."),
      ("Depois de uma derrota, o que ajuda mais a evoluir?", ["Rever a partida e achar o ponto onde ela mudou", "Culpar o adversário", "Jogar logo de novo sem olhar"],
       "A análise curta transforma a derrota em aprendizado e acalma a cabeça.")]),
]
