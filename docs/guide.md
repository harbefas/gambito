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

- **Mistakes** (`m`): inaccuracies, mistakes and blunders from your finished games that have Lichess analysis (load it with `r` on the game; the page also notices them within a minute). Tag each with one category (`tactic-missed`, `blunder`, `calculation`, `plan`, `endgame`, `opening`, `time`); a suggestion from simple rules is shown and `a` accepts it.
- **Tests**: a PGN where each game is one position: `[FEN]`, `[Area "tactics|calculation|strategy|endgame|opening"]`, optional `[Test "Name"]` and `[TimeLimit "30"]`; the mainline move and root variations are the accepted answers. Import with `i`, start with `t`. `tests/data/sample-test.pgn` is a 5-position sample. Protocol: `train_mistakes`, `train_tag_mistake`, `train_stats`, `train_stage_set`, `train_progress`, `train_test_import|list|start|answer|results`.

## Training modes

`m` in the lobby. **Woodpecker:** import a PGN (one game per puzzle: `[FEN]`, the solution as main line, optional `[Theme]`; try `docs/samples/woodpecker-sample.pgn`) or a study chapter. Cycle 1 solves the set against the clock; each next cycle repeats it with half the previous time as target. Wrong answers are recorded and the cycle continues; the history shows time, accuracy and per-puzzle times. **Calculation:** type the whole line (`Rxh7+ Kxh7 Qh5+ Kg8 Ng5`) before the board is shown; the first divergence from the stored line is reported, with an optional engine eval at the end. **Visualization:** pieces fade after N seconds and you answer by SAN, or only a move list is shown from the initial position and you answer a question. **Thinking checklist:** `K` shows the five-step card beside slow games; in training, `b` can require ticking the blunder check (ctrl+b) before a move is accepted. Settings are stored in `modes.json`.

## Daily goal, XP and streak

Every training action earns XP: guess-the-move 2, review card 3 (1 if you missed it), Woodpecker or visualization puzzle 5 (+10 for a finished cycle), calculation line 5, placement-test answer 3 (+10 finished), drill 12 (3 if not passed), Lichess puzzle 5, finished game 5 (bullet) to 30 (classical), 10 for a local game. Lichess games and puzzles played outside Gambito count too (synced every 15 minutes while signed in, once per game or puzzle; puzzles need the `puzzle:read` token scope). The lobby shows the goal ring and streak; `e` starts a **quick session** of up to 12 items (due review cards, your Woodpecker puzzles with the missed ones first, single-answer test positions) with a results screen.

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

## Academy

Press `a`. **Path** (`1`) draws the course as a winding path of lesson nodes, one season per stage (Etapa 1 "Era Romântica", and so on); it opens at the current lesson (`c` returns to it). A node is locked, available, done, mastered (★) or cracked (!, a concept is due for review: `r` starts a short review lesson). Lessons open in order inside a unit; the next unit opens when the previous unit's checkpoint is passed with 80% or more, or you can pass the checkpoint of a locked unit (test out) to jump ahead. Concepts have mastery 0-5 that decays: see `docs/course-format.md` > Mastery. Quick sessions (`e`) also pick positions from due concepts. **Course** (`2`) lists the lessons by stage; **Library** (`3`) is the concept library with search and area/stage filters. A concept card shows the definition, a live board for each example (step through the solution), related and linking concepts, and starts its lesson. A lesson mixes explanations, move-finding with automatic replies, tap-a-square, multiple choice and endgame drills; finishing gives 10 XP (+10 with full credit on every step; replaying a finished lesson gives 2). A wrong answer can be retried twice (a wrong move is explained with an engine line), `h` reveals a hint (theme, piece, square) at half credit, and Master lessons put a clock on each step. Each concept has three lessons (Learn, Practice, Master), contrast lessons for easily confused pairs, and a checkpoint at the end of every unit. Content format: `docs/course-format.md`.

**Stages** (`4`): "How this course works" (honest framing, the training week, the five-step thinking process, the coach's role) and one screen per stage (`i` on a path node opens its stage): goals, the stage's concepts with mastery (Enter opens the card), the books in order and the **exit exam**. Items tick by themselves when Gambito can compute them: the latest placement/stage test per area, the Lichess rating held for 30 days (from your rating history; "cannot be verified yet" when the history is shorter), the drill sets mastered, and the stage's concepts at mastery 2+. The others are manual checkboxes (`x`). **Books** (`5`) lists the books of your personal pack: chapters, readable text with the diagrams, links open in the browser, a bookmark per book, and `s` opens the study chapter of the game ("Logical Chess 01") on the board. **Timeline** (`6`) lays the eras from the Romantic age to the engines side by side, with the world champions, their title years and two or three famous games; a game whose moves are in the content opens on a board. **Notes**: `N` on a concept, path node, stage, book chapter or study chapter; notes are kept in `notes.json` next to your other data. **Search** (`/` or `F` in the Academy) finds concepts, lessons, stages, book text, notes and study chapters and opens the right screen.
