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
`{id (slug), name, area (tactic|mate|endgame|...), stage (1-9), theme (Lichess theme, optional), definition, examples, related:[ids], train, study}`

Example: `{fen, solution:[SAN...], source, link, caption, side, goal, result, verdict}` (`caption/side/goal/result/verdict` are used by endgame positions: `goal` win|draw for `side`, `result` white|draw|black with perfect play, `verdict` the tablebase text). Backlinks (concepts that list this one in `related`) are computed at load.

## Lesson
`{id, title, concepts:[ids], tier?, checkpoint?, steps:[Step]}`; every scored step counts as an attempt for each concept of the lesson (and as a correct answer only with full credit). `tier` is `learn | practice | master` (shown in the course list); `checkpoint: true` hides the concept ids from the client, so no concept name shows before answering.

| Step `type` | Fields | Answer |
| --- | --- | --- |
| `explain` | `text, fen?, arrows?:[{from,to}], highlights?:[squares]` | none (continue) |
| `tap` | `prompt, fen, answers:[squares], explanation?, hints?, time_limit?` | `{square}` |
| `move` | `prompt, fen, line:[SAN...], alts?:[SAN...], explanation?, hints?, time_limit?` | `{move}` per solver ply |
| `choice` | `prompt, fen?, options:[text], answer:index, explanation?, time_limit?` | `{choice}` |
| `place` | `prompt, fen, piece (e.g. "N", "q"), answers:[squares], explanation?, time_limit?` | `{square}` |
| `drill` | `prompt, fen, side, goal (win|draw), moves?, explanation?` | `{drill_session}` |

`move.line` alternates solver, opponent, solver...: the daemon plays the opponent replies itself; any move that checkmates is accepted in place of the stored one. A `drill` runs on the drills engine (`drill_start`/`drill_move`); the daemon reads the session's outcome itself, so the client cannot claim success.

`alts` are other first moves that are equally correct (accepted at the first solver ply; the step then ends): used for endgame positions where the tablebase lists every result-keeping move. `hints` (tap, move; first move only) are revealed one at a time by `{hint:true}`, in the order theme, piece, square. `time_limit` (seconds, any scored step) is the Master tier clock: the client sends `{ready:true}` when it shows the step and `{timeout:true}` when the clock runs out; the daemon also treats an answer later than the limit plus 3 s as a timeout.

**Credit and retries.** A wrong answer (tap, move, choice, place; not a drill) may be retried twice, then the solution is revealed. Per scored step: first try without hints = 2 (full), a hint or a retry = 1 (half), revealed or timed out = 0. The lesson percent is the share of the possible credit; concept progress counts only full credit as correct; a perfect lesson needs full credit everywhere. On a wrong move the daemon asks the local Stockfish for the opponent's best reply and sends `refutation` (Portuguese sentence with the line and the evaluation swing); without an engine the plain message is shown.

**XP.** Lesson finished 10, +10 if perfect; replaying a finished lesson gives 2 (see the XP table in `src/xp.rs`).

## Validation
At load every FEN must be legal, every SAN line legal from its FEN, squares valid, `answer` inside `options`, ids slugs, concept references existing. Invalid examples, lessons and references are dropped and listed in `errors` of `course_list`/`course_get`; nothing crashes.

## Tools
`tools/content/` (run with `uv run --with chess python3 -I`): `conceitos_taticos.py` (Lichess puzzle DB sample, seed 2026), `conceitos_finais.py` (Lichess tablebase), `build_course.py` (concept lessons, units, personal pack), `verify_migration.py` (diff against the vault notes; must report 0 differences).
`tier_positions.py` samples the puzzle DB (reservoir, seed 2026, popularity >= 85, plays >= 500) into `tier-positions.json` and queries the tablebase for the result-keeping moves of the endgame positions (plus mirrored / colour-swapped Lucena and Philidor); `build_course.py` reads it from GEN_DIR.
Tiers per concept, in the order Learn > Practice > Master, concept by concept inside each unit: **Learn** = the lesson below + tap steps (hanging piece, pinned piece, fork square, the piece that discovers, the mating square, the trapped piece, where they apply) + 3 more easy positions; **Practice** = 9 positions one rating band up (endgames: the tablebase `move` steps with `alts` first); **Master** = 14 mixed positions with a time limit (45/60/90 s by line length). Bands by stage (offset +0, +300, +600, +900): learn 600-1000, practice 1000-1300, master 1100-1500; thin themes widen the band by up to 600. Contrast lessons (`c-*`: pin x skewer, fork x double attack, discovered attack x discovered check, deflection x attraction, back-rank x smothered mate, Lucena x Philidor) follow the later concept of the pair; each unit ends with a checkpoint (`cp-*`, 10 mixed positions, a `choice` about the motive or the kind of ending, then the `move`), and its first lesson opens with a hand-written `explain`. No puzzle or position is used twice in the course.
Generated lesson shape (Learn): explain (definition + arrow on the key move) > move (example 1) > move (example 2) > tap (pin: the pinned piece; fork: the fork square; both checked with python-chess) or choice (which motif/pattern, 2 distractors of the same area). Endgames: explain > choice (tablebase result) > drill, per position.
