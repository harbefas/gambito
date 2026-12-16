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
`{id, title, concepts:[ids], steps:[Step]}`; every scored step counts as an attempt (and a correct answer) for each concept of the lesson.

| Step `type` | Fields | Answer |
| --- | --- | --- |
| `explain` | `text, fen?, arrows?:[{from,to}], highlights?:[squares]` | none (continue) |
| `tap` | `prompt, fen, answers:[squares], explanation?` | `{square}` |
| `move` | `prompt, fen, line:[SAN...], explanation?` | `{move}` per solver ply |
| `choice` | `prompt, fen?, options:[text], answer:index, explanation?` | `{choice}` |
| `place` | `prompt, fen, piece (e.g. "N", "q"), answers:[squares], explanation?` | `{square}` |
| `drill` | `prompt, fen, side, goal (win|draw), moves?, explanation?` | `{drill_session}` |

`move.line` alternates solver, opponent, solver...: the daemon plays the opponent replies itself; any move that checkmates is accepted in place of the stored one. A `drill` runs on the drills engine (`drill_start`/`drill_move`); the daemon reads the session's outcome itself, so the client cannot claim success.

## Validation
At load every FEN must be legal, every SAN line legal from its FEN, squares valid, `answer` inside `options`, ids slugs, concept references existing. Invalid examples, lessons and references are dropped and listed in `errors` of `course_list`/`course_get`; nothing crashes.

## Tools
`tools/content/` (run with `uv run --with chess python3 -I`): `conceitos_taticos.py` (Lichess puzzle DB sample, seed 2026), `conceitos_finais.py` (Lichess tablebase), `build_course.py` (concept lessons, units, personal pack), `verify_migration.py` (diff against the vault notes; must report 0 differences).
Generated lesson shape: explain (definition + arrow on the key move) > move (example 1) > move (example 2) > tap (pin: the pinned piece; fork: the fork square; both checked with python-chess) or choice (which motif/pattern, 2 distractors of the same area). Endgames: explain > choice (tablebase result) > drill, per position.
