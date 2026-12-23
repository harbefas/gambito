# Course content format

Content is JSON, loaded by `src/course.rs`. The open course is embedded in the binary from `content/courses/<course-id>/`; an optional **personal pack** with the same layout is read from `<data>/content/courses/<course-id>/` (and `$GAMBITO_CONTENT_DIR`) and merged at load. Use it for book-derived material that cannot be distributed. Strings are UI-neutral; the shipped course is in Brazilian Portuguese.

Each course directory has up to three files (all optional in a pack):

| File | Content |
| --- | --- |
| `course.json` | `{id, title, description, stages:[{id, title, units:[{id, title, lessons:[lesson ids]}]}]}` |
| `concepts.json` | the concept library: `[Concept]` |
| `lessons.json` | `[Lesson]` |

**Merge rules** (pack over open): courses, stages and units merge by id (a unit's lesson list is the union); a concept with an existing id keeps its fields, non-empty fields override and `examples`/`related` are appended; a lesson with an existing id is replaced.

## Concept
`{id (slug), name, area (tactic|mate|endgame|strategy|opening|practical|...), stage (1-9), theme (Lichess theme, optional), definition, examples, related:[ids], train, study}`

Example: `{fen, solution:[SAN...], source, link, caption, side, goal, result, verdict}` (`caption/side/goal/result/verdict` are used by endgame positions: `goal` win|draw for `side`, `result` white|draw|black with perfect play, `verdict` the tablebase text). Backlinks (concepts that list this one in `related`) are computed at load.

## Lesson
`{id, title, concepts:[ids], tier?, checkpoint?, steps:[Step]}`; every scored step counts as an attempt for each concept of the lesson (and as a correct answer only with full credit). `tier` is `learn | practice | master` (shown in the course list); `checkpoint: true` hides the concept ids from the client, so no concept name shows before answering.

| Step `type` | Fields | Answer |
| --- | --- | --- |
| `explain` | `text, fen?, arrows?:[{from,to}], highlights?:[squares]` | none (continue); without `highlights`, a first arrow that is a move attacking 2+ enemy pieces (king or pieces, not a mate) marks them automatically |
| `tap` | `prompt, fen, answers:[squares], explanation?, hints?, time_limit?` | `{square}` |
| `move` | `prompt, fen, line:[SAN...], alts?:[SAN...], explanation?, hints?, time_limit?` | `{move}` per solver ply |
| `choice` | `prompt, fen?, options:[text], answer:index, explanation?, time_limit?` | `{choice}` |
| `place` | `prompt, fen, piece (e.g. "N", "q"), answers:[squares], explanation?, time_limit?` | `{square}` |
| `drill` | `prompt, fen, side, goal (win|draw), moves?, explanation?` | `{drill_session}` |

`move.line` alternates solver, opponent, solver...: the daemon plays the opponent replies itself; any move that checkmates is accepted in place of the stored one. A `drill` runs on the drills engine (`drill_start`/`drill_move`); the daemon reads the session's outcome itself, so the client cannot claim success.

`alts` are other first moves that are equally correct (accepted at the first solver ply; the step then ends): used for endgame positions where the tablebase lists every result-keeping move. `hints` (tap, move; first move only) are revealed one at a time by `{hint:true}`, in the order theme, piece, square. `time_limit` (seconds, any scored step) is the Master tier clock: the client sends `{ready:true}` when it shows the step and `{timeout:true}` when the clock runs out; the daemon also treats an answer later than the limit plus 3 s as a timeout.

**Credit and retries.** A wrong answer (tap, move, choice, place; not a drill) may be retried twice, then the solution is revealed. Per scored step: first try without hints = 2 (full), a hint or a retry = 1 (half), revealed or timed out = 0. The lesson percent is the share of the possible credit; concept progress counts only full credit as correct; a perfect lesson needs full credit everywhere. On a wrong move the daemon asks the local Stockfish for the opponent's best reply and sends `refutation` (Portuguese sentence with the line and the evaluation swing); without an engine the plain message is shown.

**XP.** Lesson finished 10, +10 if perfect; replaying a finished lesson gives 2; unit completed +25; concept mastered (level 5) +20; review lesson 5 (see the XP table in `src/xp.rs`).

## Path, seasons and mastery
`course.json` stages may carry `season` (name, the era of chess history) and `intro` (2-3 sentences, pt-BR); the shipped course maps Etapa 1 "Era Romântica", 2 "Steinitz e a escola posicional", 3 "Hipermodernos", 4 "Escola soviética", 5 "Fischer e a Guerra Fria", 6 "Era dos engines" (5 and 6 have no units yet and stay hidden). Each season's unlock screen is shown once (`course_season_seen`).

**Unlocking** (`UNLOCK_PERCENT` = 80, one constant in `src/course.rs`). Inside a unit a lesson opens when the one before it is done (finished once). A unit opens when the previous unit (in course order) is passed: its checkpoint has a best of 80% or more (without a checkpoint: every lesson done). A checkpoint is always playable; passing the checkpoint of a locked unit tests out of it: that unit opens whole and the next unit unlocks. The daemon does not refuse `lesson_start` on a locked lesson (the concept card and library still start any lesson); the client shows the lock. A unit is complete when all its lessons are done and it is passed: bonus XP once.

**Mastery** (per concept, level 0-5, kept in the progress file). A finished tier lesson raises the level, never lowers it: Learn 1 (>= 80%) or 2 (100%), Practice 3 (>= 80%), Master 4 (>= 80%); contrast lessons and checkpoints do not count. Level 5 ("crowned") comes only from reviews: two successful reviews of the concept while it is due at level 4. Each raise sets `due` = now + interval of the level (days, by level 0-5: 1, 3, 7, 16, 35, 75).
**Cracked**: a concept with level >= 1 whose `due` has passed. The stored level stays, the shown `mastery` is one lower until reviewed; a cracked lesson node lists its `cracked` concept ids. **Review** is a quick-session item (`position` with `concept`; the client reports `course_review`) or a review lesson (`lesson_start {review: concept}`: up to 6 move/tap/choice/place steps of the concept's tier lessons, no clock; passing = 80%). A review of a concept that is not due changes nothing. Success: `due` = now + interval of the level (at level 4 the streak grows and the second one crowns it, interval 75). Miss: lose one level (never below 1), streak 0, `due` = now + half the interval, at least a day. The daemon clock honours GAMBITO_XP_NOW_MS (tests).

## Reference content
`reference.json` (open course; a pack may carry its own with the same keys, merged by id): `{about:[{title,text}], stages:[{id, rating, focus, goals, concepts:[ids], topics:[names without a card], books:[{title, author, notes, calibre?}], exam:[{id, text, auto?}]}], timeline:[{id, name, years, stage, summary, champions:[{name,years}], games:[{id,title,white,black,year,event,moves?}]}]}`. The open file has no `calibre` ids (Calibre library numbers stay in the personal pack, which merges them by book title). `timeline.games[].moves` is a movetext from the start position, validated at load (illegal games are dropped and listed in `errors`); a game without `moves` is shown without a board. Eras link to the course seasons by `stage`.
Exam `auto` rules: `{kind:"test", areas:[tactics|calculation|strategy|endgame|opening], min}` (latest test result per area, percent); `{kind:"rating", perf:"Rapid", min, days}` (provisional rating or fewer than 20 rated games in that speed never counts, from the account perfs; Lichess rating-history: the rating before the window and every point inside must be at least `min`; a history shorter than `days` cannot be verified); `{kind:"drills", match:[title substrings]}` (every matching drill set fully mastered); `{kind:"concepts", min}` (all of the stage's library concepts at mastery `min`); `{kind:"boss", match:[bot ids]}` (any of those bosses beaten, e.g. `boss-1`). Items without `auto` are manual (`ref_exam_set`, kept in `reference.json` of the data dir with the book bookmarks). Notes are `notes.json` in the data dir.
**Books** (personal pack only): `<data>/content/books/<id>/book.json` `{id,title,author,chapters:[{id,title,file,game?}]}`, one Markdown file per chapter and `img/`; `![[name.jpg]]` embeds become images. A chapter with `game: N` links to the study chapter whose title contains `Logical Chess NN`.

## Validation
At load every FEN must be legal, every SAN line legal from its FEN, squares valid, `answer` inside `options`, ids slugs, concept references existing. Invalid examples, lessons and references are dropped and listed in `errors` of `course_list`/`course_get`; nothing crashes.

## Tools
`tools/content/` (run with `uv run --with chess python3 -I`): `conceitos_taticos.py` (Lichess puzzle DB sample, seed 2026), `conceitos_finais.py` (Lichess tablebase), `build_reference.py` (stage screens, "how it works", timeline, the personal pack's books and Calibre ids from the vault), `build_course.py` (concept lessons, units, personal pack), `verify_migration.py` (diff against the vault notes; must report 0 differences; with the vault root, the repo root and the 2d pack it also maps every chess file of the vault to its destination and lists what has none: `vault_check.py`).
`tier_positions.py` samples the puzzle DB (reservoir, seed 2026, popularity >= 85, plays >= 500) into `tier-positions.json` and queries the tablebase for the result-keeping moves of the endgame positions (plus mirrored / colour-swapped Lucena and Philidor); `build_course.py` reads it from GEN_DIR.
Tiers per concept, in the order Learn > Practice > Master, concept by concept inside each unit: **Learn** = the lesson below + tap steps (hanging piece, pinned piece, fork square, the piece that discovers, the mating square, the trapped piece, where they apply) + 3 more easy positions; **Practice** = 9 positions one rating band up (endgames: the tablebase `move` steps with `alts` first); **Master** = 14 mixed positions with a time limit (45/60/90 s by line length). Bands by stage (offset +0, +300, +600, +900): learn 600-1000, practice 1000-1300, master 1100-1500; thin themes widen the band by up to 600. Contrast lessons (`c-*`: pin x skewer, fork x double attack, discovered attack x discovered check, deflection x attraction, back-rank x smothered mate, Lucena x Philidor) follow the later concept of the pair; each unit ends with a checkpoint (`cp-*`, 10 mixed positions, a `choice` about the motive or the kind of ending, then the `move`), and its first lesson opens with a hand-written `explain`. No puzzle or position is used twice in the course.
Generated lesson shape (Learn): explain (definition + arrow on the key move) > move (example 1) > move (example 2) > tap (pin: the pinned piece; fork: the fork square; both checked with python-chess) or choice (which motif/pattern, 2 distractors of the same area). Endgames: explain > choice (tablebase result) > drill, per position.

## Phase 2d content (strategy, openings, practical play, repertoire)
`strategy_positions.py` samples real positions from the Lichess puzzle DB (CC0) and computes the features of `strategy_features.py` (isolated, doubled, passed and backward pawns, outposts, open files, rook on the 7th, bishop pair, good/bad bishop, majority, hanging pawns, minority, development lead); the criterion of each is written in the concept definition. `build_2d.py` (reads `content_2d.py`, the hand-written Portuguese text) recomputes every answer, checks the opening traps with Stockfish, and rewrites units `e1-aberturas`, `e2-estrutura`, `e2-pratica`, `e3-estrategia` of the open course (idempotent). Concepts without a computable exercise (space, prophylaxis, do not hurry, ...) are explain + choice lessons.
`repertoire.py` builds the repertoire trees from the Lichess masters explorer (no auth; 1 request/s, cached). The user's side plays the forced opening moves, then the most played master move; the opponent branches into replies with >= 5% of the games (3, then 2, then 1). The lines are lessons of the **personal pack** (`courses/xadrez-2d/`, unit `e2-repertorio`, merged into the course by id; a pack directory with another name never replaces another pack's files) and `repertoire/repertoire.pgn` (one chapter per tree, `[Orientation "white|black"]` sets the training side on import). `chernev_positions.py` finds Logical Chess comments that explain a concept and checks the master's move with Stockfish (personal pack lessons `ch-*`, attached to the strategy units).
