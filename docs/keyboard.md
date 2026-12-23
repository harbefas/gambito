# Keyboard

Every clickable control has a key, and buttons show it. In the app, `?` shows these tables. Keys are case-sensitive. Return and keypad Enter work alike.

Navigation follows one rule: **Backspace goes back one level**, **Esc cancels**, **Enter opens or activates**, and **a creates analysis**. In a text field, Backspace deletes text. On an analysis branch, Backspace returns to its source; on a page, it goes up one level until the lobby.

## Everywhere

| Key | Action |
|---|---|
| `i` | Type a move |
| `:` | Command line |
| `?` | Help |
| `Esc` | Cancel selection, input, confirmation or sign-in; dismiss help |
| Backspace | Back one level |
| `n` | New local game |
| `w` | New window |
| `f` | Flip board |
| `C` | Challenges |
| `q` | Close this window |

## Lobby

| Key | Action |
|---|---|
| `s` / `c` | Find opponent / play computer |
| `l` | Sign in, or sign out (Enter confirms) |
| `t` / `o` / `z` / `p` / `r` | TV / openings / puzzles / profile / progress |
| `g` | Drills, sparring and the bot ladder (`b`) |
| `m` | Training modes (Woodpecker, calculation, visualization) |
| `a` | Academy: path (`1`, opens at the current lesson), course list (`2`), concept library (`3`: `/` filter, `a` area, `t` stage, Enter opens), stages (`4`), books (`5`), timeline (`6`); `/` or `F` search everything |
| `e` | Quick session: 10–15 mixed items (mistakes from your own games first), then results (XP, combo, daily goal, streak) |
| `h` | Trophies and quests: `1`–`7` groups, `s` sync Lichess games, `o` open a chest, `c` shop and collection |
| `j` `k`, Enter | Games in progress, then news |
| `x` | Delete the selected analysis board or puzzle |
| `v` / `y` / `u` | Puzzle of the day: show move / retry / open on the board |
| `b` / `Esc` | While signing in: open the browser again / cancel |

## Play screen

| Key | Action |
|---|---|
| `m` | Opponent or computer |
| `r` | Rated |
| `s` | Side |
| `1`–`8` | Computer level |
| Arrows or `hjkl`, Enter | Pick a time control or correspondence days, then play |
| `c` | Custom clock: `-` `+` minutes, `[` `]` increment |
| Backspace / `Esc` | Back (before starting a seek) / cancel the active seek |

## Board

`K` toggles the thinking checklist beside slow games (everywhere).

| Key | Action |
|---|---|
| `h` `j` `k` `l` / arrows | Move the cursor |
| Enter / Space | Select a square |
| `[` `]` | Previous / next move |
| Home / End | Start / live position |
| `e` | Engine on / off |
| `-` `+` / `d` | Decrease / increase depth / type a depth |
| `m` | Opening explorer on / off |
| `a` | Analysis board from here (branch) |
| Backspace | Source game if this is a branch; otherwise previous page |
| `x` | Delete analysis board |
| `r` | Load Lichess analysis |
| `v` `u` `y` | Puzzle hint / solution / retry |
| `n` | Next puzzle of this theme |
| `F` | FEN |
| `L` | Open on lichess.org |
| `D` `R` | Draw / resign |
| `c` | Chat with your opponent |
| `T` / `Y` | Request or accept / decline a takeback |
| `z` | Zen mode: board only |

## Pages

| Page | Keys |
|---|---|
| Challenges | `u` username, `t` time, `c` color, `v` rated, `s` send, `j` `k` select, `a` accept, `x` decline or cancel, `r` refresh |
| TV | `b` tournaments (`1`–`4` game status filters), `j` `k` channel, Enter open on board, `L` lichess.org, `z` zen |
| Tournaments (in TV) | `j` `k` select, Enter open, Backspace back, `r` refresh, `a` analysis copy, `L` lichess.org; Backspace from the tournament list returns to TV channels |
| Openings | Arrows or `hjkl` pick, Enter play, Backspace back (lobby at the starting position), Home start, `a` analyse, `m` database, `s` `r` filters, `1` `2` tabs |
| Puzzles | `[` `]` category, arrows or `hjkl` pick, Enter start, `d` difficulty |
| Training modes | `1` `2` `3` mode, `b` require blunder check, `t` fade time; Woodpecker: `j` `k` pick, Enter start, `o` import PGN, `x` delete, `s` skip; Enter focuses the answer field, ctrl+b ticks the blunder check; calculation: `a` next, `e` engine eval; visualization: `a` next, `d` fading pieces / move list |
| Drills | `j` `k` pick, Enter open or start, `n` next due, `e` classic endgames, `p` spar, `b` bot ladder, `m` type FEN / move; in a drill `y` retry, `n` next, `r` give up, `a` analyse, `s` save to study |
| Bot ladder | `j` `k` pick, Enter play, `c` your side (random, white, black); Backspace back to the drills |
| Trophies | `1`–`7` groups, `s` sync Lichess games, `o` open a chest, `c` shop and collection |
| Shop and collection | `1`–`4` shop, pieces, boards, titles; `j` `k` scroll; Buy and Equip buttons |
| Academy path | `j` `k` move, Enter start, `r` review a cracked node, `c` current lesson, `w` the lesson you miss most in your games, `i` stage screen, `N` note |
| Profile | `1`–`4` tabs, `j` `k` select, Enter open, `s` `r` `o` filters, `x` delete board, `l` sign out |
| Progress | `1`-`6` stage, `j` `k` pick test, `t` / Enter start, `m` mistakes, `i` import path; in a test `m` type move (or click), `s` skip; in mistakes `1`-`7` tag, `a` / Enter accept suggestion, `0` clear, `f` untagged / all |
| Study | `j` `k` select, Enter open, `e` starter chapters, `s` session, `m` add move, `r` review, `t` train (guess the move), `v` reveal, `a` analyse |

## Commands

Type `:` and a command, then Enter.

| Command | Action |
|---|---|
| `:local` | New local game |
| `:open ID` | Open a Lichess game |
| `:play` | Online play options |
| `:seek 10 5 [rated]` | Seek an opponent |
| `:cancel` | Cancel the seek |
| `:ai 1-8` | Play the Lichess AI |
| `:challenges` | Send and answer invitations |
| `:challenge USER [MIN INC rated]` | Challenge a player |
| `:accept ID` / `:decline ID` / `:cancelchallenge ID` | Answer an invitation |
| `:chat [MESSAGE]` | Toggle chat or send a message |
| `:takeback [no]` | Request / accept / decline a takeback |
| `:draw` / `:resign` / `:confirm` | Offer or accept a draw / resign / confirm |
| `:analyse` | Branch from the position on screen |
| `:fen FEN` | Analyse a FEN position |
| `:source` | Return to the source game |
| `:lichess` | Load Lichess analysis |
| `:explorer` | Opening explorer on / off |
| `:depth N` | Analysis depth (1–245) |
| `:delete` | Delete analysis board |
| `:puzzle` | Puzzle of the day on the board |
| `:hint` / `:solution` / `:retry` | Puzzle help |
| `:next` | Next puzzle of this theme |
| `:games` / `:profile` / `:tv` / `:openings` / `:puzzles` | Go to a page |
| `:zen` | Board only |
| `:login` / `:logout` | Connect / sign out of Lichess |
| `:window` / `:quit` | New window / close |

## Move notation

| Input | Meaning |
|---|---|
| `e4` `Nf3` `O-O` | SAN (English piece letters) |
| `e2e4` | UCI |
| `e7e8q` | Promotion |
| Quick session | Type the move and Enter; `s` shows the answer and moves on; Enter / `n` for the next item; on the results screen Enter starts another |
| Academy path | `j`/`k` or arrows move along the nodes, Enter starts (a locked node says why), `r` reviews a cracked node, `c` jumps to the current lesson; the season screen closes with Enter |
| Academy | `j`/`k` move, Enter opens or starts; concept card: `h`/`l` or arrows step the example, `[` `]` switch example, `1`-`9` follow a related concept, `s` start lesson, `r` review a cracked concept, ⌫ back |
| Academy reference | `4` stages: `j`/`k` + Enter open "How this course works" or a stage; stage screen: `j`/`k`, Enter opens a concept card, `x`/Space ticks a manual exam item, `p` path, `t` timeline, ⌫ back. Path: `i` opens the node's stage screen. `5` books: `j`/`k` + Enter, chapter list `c` continues where you stopped; reading: `j`/`k` scroll, Space/`b` page, `]` `[` next/previous chapter, `s` opens the game's study chapter, ⌫ back. `6` timeline: `h`/`l` era, `j`/`k` game, Enter opens it on the board (`h`/`l` step), `s` the era's season stage. `N` edits the note of the concept, path node, stage, book chapter or study chapter (Esc saves, empty deletes). `/` or `F` global search: type, Up/Down, Enter opens, Esc closes |
| Lesson | Click squares (click a piece, then a legal target dot; or drag it and drop; clicking another own piece switches) or press `m`/Enter to type a move (the field is not focused by itself); `1`-`9` choose; `h` next hint (costs credit); Enter/Space continue; ⌫ leave. A wrong answer can be retried twice; timed steps (Master) count down |
