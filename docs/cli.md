# CLI and protocol

## CLI

The CLI talks to the same daemon as the windows, so anything you do here shows up in open windows immediately. Add `--json` to any command for machine-readable output.

```sh
gambito open [GAME]                    # window with the lobby, or a game
gambito local                          # new local two-player game
gambito list                           # games known to the daemon
gambito status

gambito seek 10 5                      # casual by default
gambito seek 15 10 --rated
gambito cancel
gambito ai 3                           # Lichess AI, level 1-8

gambito move GAME Nf3                  # SAN or UCI
gambito draw GAME
gambito resign GAME
gambito export GAME > game.pgn
gambito watch                          # continuous NDJSON

gambito challenges
gambito challenge Friend --minutes 3 --increment 2 --color random
gambito challenge Friend --days 3 --rated
gambito accept CHALLENGE_ID
gambito decline CHALLENGE_ID
gambito cancel-challenge CHALLENGE_ID

gambito chat GAME                      # read the chat
gambito chat GAME "Good game!"
gambito takeback GAME                  # request or accept
gambito takeback GAME --decline

gambito auth < token.txt               # save a personal token
gambito daemon                         # run the daemon in the foreground
```

`open` and `local` start the daemon when it isn't running. Correspondence and color options for seeks are available in the UI, not as CLI flags.

## Protocol

The daemon listens on `$XDG_RUNTIME_DIR/gambito/socket`. Each line is a UTF-8 JSON object.

- **On connect:** clients receive `{"type": "state", ...}` with every game, and a new snapshot on each change.
- **Commands:** carry a `cmd` and an optional `request_id`:

  ```json
  {"cmd": "move", "game": "ABCDef12", "notation": "e4", "request_id": "42"}
  ```

- **Replies:** `{"type": "reply", "request_id": "42", "ok": true, "data": ...}`, or `"ok": false` with an `error` string.
- **Notices:** operational events use `{"type": "notice", ...}`.

**Evaluation.** `eval` accepts `"depth": 30` (1–245). With `"stream": true`, the requesting connection receives `{"type": "eval", ...}` events with the same `request_id` before the final reply. Each carries the game ID (`for`), ply, score, depth, target depth and principal variation. `cancel_eval` stops that connection's search, and a new `eval` request replaces it. Clients should discard updates for superseded requests.

**Drills.** `drill_examples`, `drill_import` (`pgn` or `path`, optional `title`), `drill_sets`, `drill_set` (`set`), `drill_next` (`set`), `drill_delete`, `drill_start` (`drill` id, or `fen`/`side`/`goal`/`moves`/`elo`/`skill` for sparring), `drill_move` (`session`, `notation`: SAN or UCI), `drill_resign`, `drill_state`, `drill_close`, `drill_analyse` (returns a `game` id) and `drill_study`. `GAMBITO_DRILL_MOVETIME` (ms) sets the engine's thinking time.

**Training modes.** `train_wp_import` (`pgn`, `path` or `chapter`, optional `name`), `train_wp_list`, `train_wp_delete`, `train_wp_start` (`set`), `train_wp_answer` (`notation` or `skip`), `train_wp_status` (`set` for history), `train_wp_stop`; `train_calc_check` (`line`, plus `set`+`puzzle`, `chapter`+`node`, or `fen`+`solution`; `eval: true` adds an engine score); `train_vis_start` (`set` for a fading-piece puzzle, else a move list with a question; optional `seed`, `moves`, `plies`), `train_vis_check`; `train_checklist` (`checklist`, `checklist_required`, `fade_secs`). Data lives in `modes.json`.

**XP and quick session.** `xp_status` (today, goal, streak, best, freezes, repair, 30-day history, reminder, Lichess sync status), `xp_goal` (`level`: casual, regular, intense), `xp_sync` (Lichess games and puzzles), `xp_reminder` (`enabled`, `time` "HH:MM"), `quick_start` (returns `items`), `quick_finish` (`correct`, `total`; bonus XP). Commands that earn XP add `"xp": {"gained","today","goal","reached","streak"}` to their reply. `gambito streak [--json]` reads `xp.json` directly. `GAMBITO_XP_NOW_MS` pins the XP clock for tests.

The daemon never executes shell commands from the protocol.

## Environment

| Variable | Effect |
|---|---|
| `GAMBITO_SOCKET` | Use another socket path (its directory must be mode 0700) |
| `GAMBITO_GAME` | Initial game id for the Qt host |
| `GAMBITO_STOCKFISH` | Engine executable (analysis and drills) (default `stockfish` on `PATH`) |
| `QT_QUICK_BACKEND` | `gambito open` defaults to `software`, which saves about 30 MB per window; set it to override |
| `GAMBITO_API_URL` | Loopback-only Lichess API for tests |

## Files

| Path | Contents |
|---|---|
| `$XDG_CONFIG_HOME/gambito/token` | Lichess token, mode 0600 |
| `$XDG_DATA_HOME/gambito/` | Local games, analysis boards, installed UI |
| `$XDG_RUNTIME_DIR/gambito/socket` | Daemon socket |

**Course.** `course_list` (courses, concept count, content `errors`), `course_get` (`course`: stages (with `season`, `intro`, `unlocked`) > units (`unlocked`, `complete`) > lessons with progress and path `state` (locked|available|done|mastered|cracked), `testout`, `mastery`, `cracked`; plus `current`, `due`, `new_seasons`, `unlock_percent`), `course_season_seen` (`stage`), `course_review` (`concept`, `ok` > `{progress, mastered}`; only a due concept changes), `concept_list` (`area`, `stage`, `search`), `concept_get` (`concept`: definition, examples with `fens` per ply, `related`, `backlinks`, `lessons`, `progress` with `level`, `mastery`, `cracked`, `due`), `lesson_start` (`lesson`, `concept` or `review`: a short lesson from a due concept's positions > `{session, lesson, step, total}`), `lesson_answer` (`session`, `answer` per step type, see docs/course-format.md > `{correct, expected, explanation, reply?, fen?, step_done, finished, next}`; a wrong answer with retries left returns `{correct:false, retry:true, retries_left}` and, for a move, `refutation` when the engine is available; special answers `{hint:true}` > `{hint, hints_left}`, `{ready:true}` starts a timed step's clock, `{timeout:true}` gives it up), `lesson_finish` (`session` > `{correct, total, perfect, replay, percent, concepts, mastered, unit_completed, review, xp}`; 10 XP, +10 if every step had full credit; a replay of a finished lesson gives 2). Progress is kept in `course.json`.

**Reference** (stages, books, timeline, notes, search). `ref_list` (stages with season, rating, focus), `ref_about` ("How this course works" sections), `ref_stage` (`stage`: goals, concepts with `mastery`, topics, books, `exam` items `{id, text, auto, ok, detail, checked, done}`, `exam_done`; the daemon adds the facts for the auto items: latest training test per area, drill sets, Lichess rating history), `ref_exam_set` (`stage`, `item`, `checked`: manual items), `ref_timeline` (eras with champions and games; games with moves carry `moves` and `fens`). Books of the personal pack: `book_list`, `book_get` (`book`), `book_chapter` (`book`, `chapter`: `blocks` of `{t:"text", md}` and `{t:"img", src}`), `book_bookmark` (`book`, `chapter`, `pos` 0-1). Notes: `note_get` (`key`), `note_set` (`key`, `text`; empty deletes), `note_list`; keys are `concept:<id>`, `lesson:<id>`, `stage:<n>`, `book:<book>/<chapter>`, `study:<chapter>`. `search_all` (`q`): results `{kind, id, title, snippet}` over stages, concepts, lessons, book text, notes and study chapters. A lesson `move` step carries `legal` (UCI list); a reply that goes on carries the `legal` moves of the new position.
