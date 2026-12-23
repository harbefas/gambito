# Guide

Every action below has a key; [keyboard.md](keyboard.md) lists them all, and `?` shows them in the app.

- [Windows and the daemon](#windows-and-the-daemon)
- [Lobby](#lobby)
- [Playing](#playing)
- [Challenges, chat and takebacks](#challenges-chat-and-takebacks)
- [Analysis](#analysis)
- [Openings](#openings)
- [Puzzles](#puzzles)
- [Lichess TV](#lichess-tv)
- [Profile](#profile)

## Windows and the daemon

The daemon owns games, clocks, Lichess streams and the engine. Windows are views: `w` opens another window on the current game, and windows of the same game share moves while keeping their own selection, orientation and focus. `q` closes a window; the daemon and your games keep running.

A single Qt Quick process hosts every window. Views (lobby, board, profile, TV, openings, puzzles) load only while shown, which keeps the lobby compact and a board responsive in tiled panes.

## Lobby

The lobby adapts to its pane: full width shows TV, the puzzle of the day and a side column; narrower panes put the lists below the boards or stack everything in one scrolling column.

- **Tiles:** new local game (`n`), find opponent (`s`), play computer (`c`), open a game by ID (`:open ID`).
- **Lichess TV:** the featured game with titles, ratings and running clocks. Click it to watch on Gambito's board, or open the TV page with `t`.
- **Puzzle of the day:** solve it in place: click a piece, then its target. `v` shows the move, `y` retries, `u` opens it on the full board.
- **In progress and news:** `j`/`k` move through your games and then the Lichess blog; Enter opens the game or the post.

None of these need an account; playing online does.

## Playing

**Moves.** Move the cursor with `hjkl` or the arrows and select with Enter or Space, or press `i` and type SAN or UCI (`Nf3`, `O-O`, `e2e4`, `e7e8q`). Promotions open a piece picker. `[` `]` step through the moves and Home/End jump to the start or the live position; the mouse wheel and move list also rewind. Moves can't be played while viewing an earlier position.

**Online.** `s` opens the opponent screen: Rapid, Classical and correspondence, casual or rated, with your color. Bullet and Blitz are hidden there, because Lichess does not pair third-party apps in those seek pools. `c` challenges the Lichess AI at levels 1–8 with any time control. Online moves wait for the server's confirmation. `D` offers or accepts a draw and `R` resigns; both ask for Enter.

**Local.** `n` starts a two-player game on one board, without clocks. Local games are saved and can be exported as PGN.

**Notifications.** Game starts, opponent moves, draw offers and results show as desktop notifications via `notify-send`.

**Zen mode.** On a board, `z` hides the side panel and command bar, for small tiled panes. Keys keep working, and `i` or `:` brings the command bar back while you type.

## Challenges, chat and takebacks

`C` opens challenges from anywhere: send one to a player (Blitz, Rapid, Classical or correspondence; casual or rated; color) and accept, decline or cancel pending invitations. On that screen, `u` focuses the username, `t` cycles the time control, `c` the color, `v` toggles rated and `s` sends. `j`/`k` select an invitation, `a` accepts, `x` declines or cancels and `r` refreshes. Real-time invitations expire after 20 seconds.

In your own online game, `c` switches the side panel between the move list and chat with your opponent. Enter sends, Esc returns focus to the board, and a failed send keeps your draft. The panel keeps the last 100 messages, shown as plain text.

`T` requests a takeback or accepts your opponent's; `Y` declines. The board changes only when Lichess confirms.

## Analysis

**Stockfish.** `e` toggles the evaluation bar, score, principal variation and a best-move arrow. Scores are from White's side. The search streams updates up to the target depth (1–245, default 30), with no time limit: `-` and `+` change the depth, `d` types it. Changing position or turning the engine off cancels the search. Without a local engine, Gambito uses the Lichess cloud evaluation cache, which has a fixed depth.

**Lichess computer analysis.** Finished Lichess games show the analysis Lichess already has: per-move evaluations, `?!` inaccuracies, `?` mistakes and `??` blunders with comments and the better line, arrows for the played and best moves, and each side's accuracy. Gambito doesn't request analysis (the API has no endpoint for it): request it on lichess.org (`L`), then press `r` to load it.

**Analysis boards.** `a` creates a saved analysis board from the position on screen, whether that's the live position or a rewound move in a local or finished game. To branch, rewind an analysis board and press `a` again; variations are listed under the source board. Backspace returns to the source and `x` deletes a board and its branches (with confirmation). `:fen FEN` or the *FEN* button starts from any position. PGN export contains the selected line.

**Book.** `m` shows the opening explorer for the position on the board. Clicking a move plays it; on a finished game it branches an analysis board first.

**Fair play.** The daemon blocks the engine, explorer and analysis boards in your own live online games, including while rewinding. Other players' live games (TV, for example) can be analysed.

## Openings

`o` opens the opening explorer (requires a Lichess account). It shows the current position with its name, ECO code, game count and results, then popular continuations as boards. Arrows or `hjkl` pick a card, Enter plays it, Backspace goes back one move (or to the lobby from the starting position), Home returns to the start and `a` opens the line as an analysis board.

`m` switches between the Masters and Lichess databases; with Lichess, `s` and `r` cycle the speed and rating filters. `2` lists example games: Masters games open as analysis boards, Lichess games open for watching.

## Study

`d` opens the local study library. It keeps notebooks and chapters in `studies.json`, so your notes work offline and remain yours. Press `e` to add a small starter set, then select a chapter with `j`/`k` and Enter. A chapter stores a move tree, comments, board marks, a training side and review cards. Add a move with `m`, or open a position as a normal analysis board with `a`.

Press `S` on a finished game to save it as a chapter. If Lichess analysis is loaded, positions marked as mistakes get their better line and become review candidates. The chapter export uses PGN, including comments, variations, NAGs and standard board annotations, so it can move between Gambito and other chess tools.

Press `t` in a chapter to train it as a guess-the-move exercise: opponent moves play automatically, the stored move and its comment stay hidden, and `v` reveals the move. A different move is checked with the local Stockfish and reported as a verdict with the centipawn difference from the stored move (for example "Playable, but the master's move is better"), without counting as a blunder. Once you play or reveal the move, its comment appears, and at the end of the line you see how many moves you matched on the first try and your average loss. The score is kept for the session only.

Cards use a small spaced-review queue. `s` starts a 20-minute session; `r` opens a card, Enter submits a move, and `1`/`3` grade it Again or Good. A different move is reported as different from the stored line, which lets you explore alternatives without labeling them as blunders.

## Progress

`r` opens the progress page: your stage (1-6, Fundamentos to GM), the latest position-test score per area, mistake stats of the last 30 days and weekly volume (games, solved puzzles, review cards). Data lives in `training.json`.

- **Mistakes** (`m`): your mistakes and blunders, found automatically. Games played in Gambito with Lichess analysis are read directly; every synced Lichess game is checked too, with Lichess's own analysis when it has one and with the local Stockfish otherwise (the same winning-chance thresholds as Lichess). Each mistake shows the board with your move in red and the better move in green, and names the tactic: one you **missed** (the best line was a fork, pin, skewer, mate or free piece) or one your move **allowed** (the opponent's refutation). Tag each with one category (`tactic-missed`, `blunder`, `calculation`, `plan`, `endgame`, `opening`, `time`); the suggestion follows the tactic, and `a` accepts it. The tactical ones come back in quick sessions until you fix them (see below).
- **Tests**: a PGN where each game is one position: `[FEN]`, `[Area "tactics|calculation|strategy|endgame|opening"]`, optional `[Test "Name"]` and `[TimeLimit "30"]`; the mainline move and root variations are the accepted answers. Import with `i`, start with `t`. `tests/data/sample-test.pgn` is a 5-position sample. Protocol: `train_mistakes`, `train_tag_mistake`, `train_stats`, `train_stage_set`, `train_progress`, `train_test_import|list|start|answer|results`.

## Training modes

`m` in the lobby. **Woodpecker:** import a PGN (one game per puzzle: `[FEN]`, the solution as main line, optional `[Theme]`; try `docs/samples/woodpecker-sample.pgn`) or a study chapter. Cycle 1 solves the set against the clock; each next cycle repeats it with half the previous time as target. Wrong answers are recorded and the cycle continues; the history shows time, accuracy and per-puzzle times. **Calculation:** type the whole line (`Rxh7+ Kxh7 Qh5+ Kg8 Ng5`) before the board is shown; the first divergence from the stored line is reported, with an optional engine eval at the end. **Visualization:** pieces fade after N seconds and you answer by SAN, or only a move list is shown from the initial position and you answer a question. **Thinking checklist:** `K` shows the five-step card beside slow games; in training, `b` can require ticking the blunder check (ctrl+b) before a move is accepted. Settings are stored in `modes.json`.

## Daily goal, XP and streak

Every training action earns XP: guess-the-move 2, review card 3 (1 if you missed it), Woodpecker or visualization puzzle 5 (+10 for a finished cycle), calculation line 5, placement-test answer 3 (+10 finished), drill 12 (3 if not passed), Lichess puzzle 5, finished game 5 (bullet) to 30 (classical), 10 for a local game. Lichess games and puzzles played outside Gambito count too (synced every 15 minutes while signed in, once per game or puzzle; puzzles need the `puzzle:read` token scope). The lobby shows the goal ring and streak; `e` starts a **quick session** of up to 12 items with a results screen: up to three positions from your own games first, then due course concepts, review cards, your Woodpecker puzzles (missed ones first) and single-answer test positions.

**Your own mistakes.** A tactic you missed in a real game comes back as "find the fork you missed"; a move that allowed one comes back from the opponent's side ("you played d5?, find the fork it allowed", your move drawn as a red arrow). After you answer, the right move is drawn in green. Answer it right three times in a row (after 1, 3 and 7 days) and it is fixed: 4 XP per correct answer, 15 when fixed. The Academy marks the concepts you keep missing (see Academy).

The goal is casual 10, regular 30 (default) or intense 60 XP a day (`xp_goal`). The streak counts consecutive local days that reach the goal. Every 7 streak days earns a freeze (hold at most 2), used automatically on a missed day. After a break, reaching double the goal the next day restores the streak (once per break). A daily reminder (`xp_reminder`, off by default) sends a neutral notification if the goal is still open. `gambito streak --json` prints the status without the daemon, for status bars.

## Puzzles

`z` opens the puzzle themes in Lichess's categories (Recommended, Phases, Motifs, Advanced, Mates, Mate themes, Special moves, Goals, Lengths, Origin, and By opening). `[` `]` switch category, arrows or `hjkl` pick a theme, `d` cycles the difficulty and Enter opens the next puzzle on the board.

On the board, the opponent's replies play automatically and wrong moves are refused. `v` shows a hint, `u` the solution and `y` restarts. Rating, themes and the engine stay hidden until the puzzle is solved. `n` continues with the next puzzle of the theme.

When you're signed in, puzzles come from your account and each result is sent to Lichess once, so it counts toward your puzzle rating. A puzzle solved with no mistakes counts as a win; a wrong move or showing the solution counts as a loss.

## Drills and sparring

`g` opens the drills. A drill is a position, your side and a goal; you play it out against a dedicated local Stockfish (full strength, its own process) and the daemon judges the result. `e` loads the classic endgames (K+Q, K+R, Lucena, Philidor, K+P opposition). Enter opens a set, then a drill; `n` starts the next due one (failed drills first, then new ones, then those still learning). A drill passed twice in a row is mastered.

- **win**: checkmate wins. A drill that starts with pawns is also won when every pawn is gone and the engine rates your side at +6.00 or better after your move (Lucena, K+P: promotion counts). Drawn results, being mated or running out of moves fail it.
- **draw**: stalemate, insufficient material, threefold repetition or the fifty-move rule succeed; so does reaching the move limit with the engine eval within ±1.0. Being mated or a worse eval at the limit fail.
- **play** (sparring): no judging. The side panel on the drills page starts any FEN against a weakened engine (`UCI_Elo`, 1320-3190); `a` opens the game as an analysis board and `s` saves it as a study chapter.

Click or type moves (`m`); `y` retries, `n` goes to the next drill, `r` gives up (counts as failed). Attempts are stored in `drills.json`.

### Bot ladder and bosses

`b` on the drills page (or `:bots`) opens nine named bots, from Pip (≈800, still learning how the pieces move) to Kaissa (2500). Each has a style and an opening book: Rosa brings the queen out early, Clara plays gambits, Otto the Ruy Lopez and the Queen's Gambit, Ilse hypermodern systems, Boris the Najdorf, and **Mirror** plays the other side of your own repertoire notebooks (study notebooks with "repert" in the title). After the book the local Stockfish plays at the bot's strength (`UCI_Elo` from 1320; the three weakest use skill 0 and a depth limit, so their ratings are estimates). Beating a bot unlocks the next; your wins, draws and losses are kept per bot. `c` picks your side. A game ends in checkmate, a draw, your resignation (`r`), or as a win once every pawn is gone and the engine rates you +6. The first win against each bot gives 30 XP.

Under the ladder are the **bosses**, always open. One boss per course stage (The Gatekeeper 1200, The Tactician 1600, The Strategist 2000, The Calculator 2200, The Master 2400, The Champion 2700): beating it ticks that stage's exit-exam item. **Famous games**: the Opera Game, the Immortal Game, the Evergreen Game and the Game of the Century. You play the winner (Morphy, Anderssen, or Fischer as Black) and the bot answers with the historical moves; leave the line and Stockfish at 2200 defends from there, and you still have to win. The first win against each boss gives 50 XP.

Import a set from PGN, one game per drill, with `[FEN]`, `[Goal "win|draw|play"]`, `[Side "white|black"]` and optionally `[Moves "40"]`, `[Elo "1500"]`, `[Title]`, `[Source]`; `[Event]` names the set. See `examples/drills-classics.pgn`.

## Lichess TV

`t` opens every TV channel: Top rated, Bullet, Blitz, Rapid, Classical, UltraBullet, Bot and Computer. You get a large live board, the players' head-to-head score and the move list. `j`/`k` switch channels, Enter opens the game on Gambito's own board (as a spectator; the engine and analysis boards work), and `L` opens it on lichess.org. The stream replays the game from the start and continues live to the result.

### Tournament broadcasts

In TV, press `b` or click **Tournaments** to browse live and recent events. Use `j`/`k` and Enter to open a tournament, round, then game; Backspace goes up one level. Backspace from the tournament list returns to TV channels. Broadcasts remain separate from your games.

A live round stream updates boards, move histories, clocks and results as Lichess receives them. The round shows counts of games in progress, finished, and awaiting their first move. Filter with `1` (all), `2` (in progress), `3` (finished), or `4` (not started). The selected board stays open even if its result removes it from the current filter.

The connection indicator and last-update age distinguish a quiet board from a disconnected feed. Clocks show the source's last reported reading; missing clocks appear as a dash. The event may impose a broadcast delay. `r` refreshes and reconnects a failed stream; `L` opens the current event or game on Lichess. Disconnections preserve the boards and retry after a minute. Leaving the round closes its stream.

Press `a` or click **Open analysis copy** to create a local analysis board with the game's main line. This is a snapshot; it does not continue following the broadcast. Standard chess and standard positions are supported.

Tournament details use Lichess's `study:read` permission. If Lichess reports a missing permission, sign out and connect again to grant it. The tournament directory itself is public.

## Profile

`p` opens your profile: member since, play time and results, ratings per speed with a history chart and stats (peak, lowest, best win, worst loss, streaks).

- **Games (`1`):** full Lichess history, loaded as you scroll, with your accuracy when analysis exists. `s`, `r` and `o` cycle the speed, rated and result filters.
- **Boards (`2`):** analysis boards, puzzles and finished local games; `x` deletes one.
- **Activity (`3`):** recent Lichess activity.
- **Puzzles (`4`):** puzzle rating, the dashboard for the last 30 days (widening to 90 or 365 when empty), recent results and your weakest themes first. Enter practises one.

`C` or *Challenges* opens invitations, and `l` signs out after you confirm with Enter. Profile data is cached by the daemon for five minutes.

## Trophies, quests and the shop

`h` opens the trophy case. **Achievements** come from your real Lichess games (synced every 15 minutes, `s` syncs now) and from training: wins and short wins, each album mate pattern (back rank, smothered, Arabian, Opera, Anastasia, Boden), underpromotion, beating someone rated 200+ above you, comebacks from −3 and games without a blunder (judged by Lichess analysis or the local Stockfish), converting Lucena and holding Philidor, wins with your repertoire, Lichess rating peaks, streaks, XP, perfect sessions and lessons, units, mastered concepts, bots and bosses beaten, mistakes fixed, and a few secret ones. Each has bronze, silver and gold tiers (some go higher), a rarity, and an unlock animation. `1`–`7` filter by group.

**Quests**: three daily and two weekly, picked from what you actually train. Each pays gems (💎); finishing all of a day's or a week's quests gives a chest (`o` opens it). Achievements pay gems once per tier, by rarity.

**Shop and collection** (`c`, or `:shop`): spend gems on cosmetics. Nothing affects training. There are eight piece sets (cburnett, merida, mpchess, chessnut, celtic, fantasy, pixel and papercut, all open-licensed, credited in `ui/pieces/ATTRIBUTION.md`), board themes (Tournament, Walnut, Zürich 1953, Midnight…) and titles shown next to your name; some come only from chests or achievements. The shop offers four items a day. The default font glyphs and your desktop board colours stay the default.

## Academy

Press `a`. **Path** (`1`) draws the course as a winding path of lesson nodes, one season per stage (Etapa 1 "Era Romântica", and so on); it opens at the current lesson (`c` returns to it). A node is locked, available, done, mastered (★) or cracked (!, a concept is due for review: `r` starts a short review lesson). Lessons open in order inside a unit; the next unit opens when the previous unit's checkpoint is passed with 80% or more, or you can pass the checkpoint of a locked unit (test out) to jump ahead. Concepts have mastery 0-5 that decays: see `docs/course-format.md` > Mastery. Quick sessions (`e`) also pick positions from due concepts. **Course** (`2`) lists the lessons by stage; **Library** (`3`) is the concept library with search and area/stage filters. A concept card shows the definition, a live board for each example (step through the solution), related and linking concepts, and starts its lesson. A lesson mixes explanations, move-finding with automatic replies, tap-a-square, multiple choice and endgame drills; finishing gives 10 XP (+10 with full credit on every step; replaying a finished lesson gives 2). A wrong answer can be retried twice (a wrong move is explained with an engine line), `h` reveals a hint (theme, piece, square) at half credit, and Master lessons put a clock on each step. Each concept has three lessons (Learn, Practice, Master), contrast lessons for easily confused pairs, and a checkpoint at the end of every unit. Content format: `docs/course-format.md`.

The boards show what a move does. A correct move appears first on its own, as a green arrow with the enemy pieces it now attacks marked in red ("Nd2+ attacks the king and the queen"); the reply follows as a grey arrow. A lesson's opening explanation marks the targets the same way when its arrow is a fork or another multiple attack. A missed step shows your move in red and the right one in green, and the end of the lesson repeats the positions you didn't solve first time on small boards. Concept examples draw each move as you step through them. Finished path lessons show your best score until mastery starts counting.

**Your games on the path.** Concepts and path lessons whose tactic you keep missing in your own games show "missed N× in your games", and `w` on the path jumps to the open lesson you miss most. The path's stage marker points to that stage's boss (Drills → `b`).

**Stages** (`4`): "How this course works" (honest framing, the training week, the five-step thinking process, the coach's role) and one screen per stage (`i` on a path node opens its stage): goals, the stage's concepts with mastery (Enter opens the card), the books in order and the **exit exam**. Items tick by themselves when Gambito can compute them: the latest placement/stage test per area, the Lichess rating held for 30 days (from your rating history; "cannot be verified yet" when the history is shorter), the drill sets mastered, and the stage's concepts at mastery 2+. The others are manual checkboxes (`x`). **Books** (`5`) lists the books of your personal pack: chapters, readable text with the diagrams, links open in the browser, a bookmark per book, and `s` opens the study chapter of the game ("Logical Chess 01") on the board. **Timeline** (`6`) lays the eras from the Romantic age to the engines side by side, with the world champions, their title years and two or three famous games; a game whose moves are in the content opens on a board. **Notes**: `N` on a concept, path node, stage, book chapter or study chapter; notes are kept in `notes.json` next to your other data. **Search** (`/` or `F` in the Academy) finds concepts, lessons, stages, book text, notes and study chapters and opens the right screen.
