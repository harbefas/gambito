//! Play-out drills and sparring: the user plays a position against a dedicated local Stockfish, the daemon judges the result.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Position, fen::Fen, san::SanPlus, uci::UciMove};
use std::{collections::{BTreeMap, VecDeque}, path::PathBuf, process::Stdio, sync::Arc, time::Duration};
use tokio::{io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines}, process::{Child, ChildStdin, ChildStdout}, sync::Mutex};
use crate::game::{Game, now_ms};

pub const EXAMPLES: &str = include_str!("../examples/drills-classics.pgn");
const WIN_CP: i64 = 600;
const HOLD_CP: i64 = 100;

#[derive(Clone, Serialize, Deserialize, Default)]
struct Store { version: u32, next_id: u64, sets: Vec<Set>, #[serde(default)] bots: BTreeMap<String, [u32; 3]> }
#[derive(Clone, Serialize, Deserialize)]
struct Set { id: String, title: String, drills: Vec<Drill> }
#[derive(Clone, Serialize, Deserialize)]
struct Drill { id: String, title: String, source: String, fen: String, side: String, goal: String, moves: Option<u32>, elo: Option<u32>, attempts: Vec<Attempt> }
#[derive(Clone, Serialize, Deserialize)]
struct Attempt { at: u64, success: bool, moves: u32, reason: String }

impl Drill {
    /// new | failed | learning | mastered (the last two attempts passed). Sparring never changes status.
    fn status(&self) -> &'static str {
        let n = self.attempts.len();
        match self.attempts.last() { None => "new", Some(a) if !a.success => "failed", Some(_) if n >= 2 && self.attempts[n - 2].success => "mastered", _ => "learning" }
    }
    fn summary(&self) -> Value { json!({"id":self.id,"title":self.title,"source":self.source,"fen":self.fen,"side":self.side,"goal":self.goal,"moves":self.moves,"elo":self.elo,"status":self.status(),"attempts":self.attempts.len(),"last":self.attempts.last()}) }
}
impl Set {
    fn summary(&self) -> Value {
        let count = |s: &str| self.drills.iter().filter(|d| d.status() == s).count();
        json!({"id":self.id,"title":self.title,"total":self.drills.len(),"new":count("new"),"failed":count("failed"),"learning":count("learning"),"mastered":count("mastered")})
    }
    /// Failed drills first (oldest failure first), then new ones in set order, then drills still learning.
    fn next(&self) -> Option<&Drill> {
        let last_at = |d: &Drill| d.attempts.last().map_or(0, |a| a.at);
        let mut failed: Vec<&Drill> = self.drills.iter().filter(|d| d.status() == "failed").collect();
        failed.sort_by_key(|d| last_at(d));
        failed.first().copied().or_else(|| self.drills.iter().find(|d| d.status() == "new")).or_else(|| self.drills.iter().filter(|d| d.status() == "learning").min_by_key(|d| last_at(d)))
    }
}

fn parse_fen(fen: &str) -> Result<Chess> {
    if fen.is_empty() || fen == "startpos" { return Ok(Chess::default()); }
    Ok(fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?)
}
fn fen_of(pos: &Chess) -> String { Fen::from_position(pos, EnPassantMode::Legal).to_string() }
fn color_name(c: Color) -> &'static str { if c.is_white() { "white" } else { "black" } }

/// One game per drill: `[FEN]` (required), `[Goal]` win|draw|play, `[Side]`, `[Moves]`, `[Elo]`, `[Title]`/`[Event]`, `[Source]`.
fn parse_drills(text: &str) -> Result<Vec<(String, Drill)>> {
    let mut games: Vec<BTreeMap<String, String>> = vec![];
    let (mut cur, mut body) = (BTreeMap::new(), false);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            if body { games.push(std::mem::take(&mut cur)); body = false; }
            let inner = &line[1..line.len() - 1];
            if let Some((key, value)) = inner.split_once(' ') { cur.insert(key.to_owned(), value.trim().trim_matches('"').replace("\\\"", "\"")); }
        } else if !line.is_empty() { body = true; }
    }
    if !cur.is_empty() { games.push(cur); }
    ensure!(!games.is_empty(), "No drills found in the PGN");
    let mut set_title = String::new();
    let mut out = vec![];
    for (i, h) in games.iter().enumerate() {
        let title = h.get("Title").or(h.get("Event")).cloned().unwrap_or_else(|| format!("Drill {}", i + 1));
        if set_title.is_empty() { if let Some(e) = h.get("Event") { set_title = e.clone(); } }
        let fen = h.get("FEN").with_context(|| format!("Drill \"{title}\" has no [FEN]"))?;
        let pos = parse_fen(fen).with_context(|| format!("Drill \"{title}\": invalid FEN"))?;
        let goal = h.get("Goal").map_or("win".to_owned(), |g| g.to_lowercase());
        ensure!(["win", "draw", "play"].contains(&goal.as_str()), "Drill \"{title}\": Goal must be win, draw or play");
        let side = h.get("Side").map_or_else(|| color_name(pos.turn()).to_owned(), |s| s.to_lowercase());
        ensure!(side == "white" || side == "black", "Drill \"{title}\": Side must be white or black");
        let tl = title.clone();
        let number = |key: &str| h.get(key).map(|v| v.parse::<u32>().ok().filter(|n| *n > 0).with_context(|| format!("Drill \"{tl}\": invalid {key}"))).transpose();
        out.push((set_title.clone(), Drill { id: String::new(), title, source: h.get("Source").or(h.get("Site")).cloned().unwrap_or_default(), fen: fen_of(&pos), side, goal, moves: number("Moves")?, elo: number("Elo")?, attempts: vec![] }));
    }
    Ok(out)
}

/// Dedicated UCI process for one session: its strength options are its own, and searches never
/// queue behind (or cancel) the shared analysis engine in `engine.rs`.
struct Stockfish { _child: Child, stdin: ChildStdin, lines: Lines<BufReader<ChildStdout>>, movetime: u64, depth: Option<u32> }
impl Stockfish {
    async fn spawn(elo: Option<u32>, skill: Option<u32>, depth: Option<u32>) -> Result<Self> {
        let program = std::env::var("GAMBITO_STOCKFISH").unwrap_or_else(|_| "stockfish".into());
        let mut child = tokio::process::Command::new(program).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().context("Stockfish is not installed (set GAMBITO_STOCKFISH)")?;
        let (stdin, out) = (child.stdin.take().context("no stdin")?, child.stdout.take().context("no stdout")?);
        let limited = elo.is_some() || skill.is_some_and(|s| s < 20);
        let movetime = std::env::var("GAMBITO_DRILL_MOVETIME").ok().and_then(|v| v.parse().ok()).unwrap_or(if limited { 300 } else { 700 });
        let mut sf = Self { _child: child, stdin, lines: BufReader::new(out).lines(), movetime, depth };
        sf.send("uci").await?;
        let (mut elo_range, mut name) = ((1320u32, 3190u32), String::new());
        loop {
            let line = sf.next().await?;
            if let Some(n) = line.strip_prefix("id name ") { name = n.to_owned(); }
            if line.starts_with("option name UCI_Elo ") {
                let t: Vec<&str> = line.split_whitespace().collect();
                let at = |k: &str| t.iter().position(|x| *x == k).and_then(|i| t.get(i + 1)?.parse::<u32>().ok());
                elo_range = (at("min").unwrap_or(1320), at("max").unwrap_or(3190));
            }
            if line == "uciok" { break; }
        }
        let _ = name;
        sf.send("setoption name Threads value 1").await?;
        sf.send("setoption name Hash value 16").await?;
        if let Some(elo) = elo {
            sf.send("setoption name UCI_LimitStrength value true").await?;
            sf.send(&format!("setoption name UCI_Elo value {}", elo.clamp(elo_range.0, elo_range.1))).await?;
        }
        if let Some(skill) = skill { sf.send(&format!("setoption name Skill Level value {}", skill.min(20))).await?; }
        sf.send("isready").await?;
        while sf.next().await? != "readyok" {}
        Ok(sf)
    }
    async fn send(&mut self, c: &str) -> Result<()> { self.stdin.write_all(format!("{c}\n").as_bytes()).await?; self.stdin.flush().await?; Ok(()) }
    async fn next(&mut self) -> Result<String> {
        tokio::time::timeout(Duration::from_secs(15), self.lines.next_line()).await.context("Stockfish timed out")??.context("Stockfish exited")
    }
    /// Best move (UCI) and the score in centipawns for the side to move (mates as ±(10000 - distance)).
    async fn search(&mut self, start: &str, moves: &[String]) -> Result<(String, Option<i64>)> {
        let fen = if start == "startpos" { "startpos".to_owned() } else { format!("fen {start}") };
        self.send(&format!("position {fen} moves {}", moves.join(" "))).await?;
        self.send(&format!("go movetime {}{}", self.movetime, self.depth.map(|d| format!(" depth {d}")).unwrap_or_default())).await?;
        let mut score = None;
        loop {
            let line = self.next().await?;
            if let Some(rest) = line.strip_prefix("bestmove ") {
                let best = rest.split_whitespace().next().unwrap_or("(none)");
                ensure!(best != "(none)", "Stockfish has no move");
                return Ok((best.to_owned(), score));
            }
            if line.starts_with("info ") && line.contains(" pv ") {
                let t: Vec<&str> = line.split_whitespace().collect();
                if let Some(i) = t.iter().position(|x| *x == "score") && let Some(v) = t.get(i + 2).and_then(|v| v.parse::<i64>().ok()) {
                    score = Some(if t[i + 1] == "mate" { v.signum() * (10_000 - v.abs().min(100)) } else { v });
                }
            }
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum Verdict { Continue, Success(String), Fail(String), Over(String) }
#[derive(Debug, PartialEq)]
enum Terminal { Mate(Color), Draw(&'static str) }

fn terminal(pos: &Chess, repetitions: usize) -> Option<Terminal> {
    if pos.is_checkmate() { Some(Terminal::Mate(!pos.turn())) }
    else if pos.is_stalemate() { Some(Terminal::Draw("stalemate")) }
    else if pos.is_insufficient_material() { Some(Terminal::Draw("insufficient material")) }
    else if repetitions >= 3 { Some(Terminal::Draw("threefold repetition")) }
    else if pos.halfmoves() >= 100 { Some(Terminal::Draw("fifty-move rule")) }
    else { None }
}
/// Result of a finished game for the drill's goal.
fn judge_terminal(goal: &str, user: Color, t: Terminal) -> Verdict {
    match (goal, t) {
        ("play", Terminal::Mate(w)) => Verdict::Over(format!("checkmate, {} wins", color_name(w))),
        ("play", Terminal::Draw(r)) => Verdict::Over(format!("draw by {r}")),
        (_, Terminal::Mate(w)) if w == user => Verdict::Success("checkmate".into()),
        (_, Terminal::Mate(_)) => Verdict::Fail("you were checkmated".into()),
        ("draw", Terminal::Draw(r)) => Verdict::Success(format!("draw by {r}")),
        (_, Terminal::Draw(r)) => Verdict::Fail(format!("only a draw by {r}")),
    }
}
/// After the user's move and the engine's search of the resulting position (`eval` is the user's view in centipawns).
/// win: no mate yet, but a drill that started with pawns is won once every pawn is gone and the engine rates it >= +6.
/// A drill without pawns must end in checkmate. A move limit that runs out fails a win and judges a draw by the eval (within +-1.0).
fn judge_after_move(goal: &str, pos: &Chess, started_with_pawns: bool, user_moves: u32, limit: Option<u32>, eval: Option<i64>) -> Verdict {
    let out_of_moves = limit.is_some_and(|l| user_moves >= l);
    match goal {
        "win" if started_with_pawns && !pos.board().pawns().any() && eval.is_some_and(|e| e >= WIN_CP) => Verdict::Success(format!("converted: engine eval {}", pawns(eval.unwrap_or(0)))),
        "win" if out_of_moves => Verdict::Fail("out of moves".into()),
        "draw" if out_of_moves => match eval { Some(e) if e.abs() <= HOLD_CP => Verdict::Success(format!("held to the move limit: engine eval {}", pawns(e))), Some(e) => Verdict::Fail(format!("out of moves with engine eval {}", pawns(e))), None => Verdict::Fail("out of moves".into()) },
        _ => Verdict::Continue,
    }
}
fn pawns(cp: i64) -> String { if cp.abs() >= 9000 { "mate".into() } else { format!("{:+.2}", cp as f64 / 100.0) } }

struct Session {
    id: String, set: Option<String>, drill: Option<String>, title: String, goal: String, user: Color, start_fen: String,
    moves: Vec<String>, sans: Vec<String>, user_moves: u32, limit: Option<u32>, elo: Option<u32>, skill: Option<u32>,
    started_with_pawns: bool, eval: Option<i64>, result: Option<Verdict>, engine: Option<Stockfish>,
    bot: Option<String>, book: Vec<String>, first_win: bool, left_book: bool,
}
impl Session {
    fn position(&self) -> Result<Chess> {
        let mut pos = parse_fen(&self.start_fen)?;
        for m in &self.moves { let m = m.parse::<UciMove>()?.to_move(&pos)?; pos.play_unchecked(m); }
        Ok(pos)
    }
    fn repetitions(&self) -> Result<usize> {
        let key = |p: &Chess| fen_of(p).split_whitespace().take(4).collect::<Vec<_>>().join(" ");
        let mut pos = parse_fen(&self.start_fen)?;
        let mut keys = vec![key(&pos)];
        for m in &self.moves { let m = m.parse::<UciMove>()?.to_move(&pos)?; pos.play_unchecked(m); keys.push(key(&pos)); }
        Ok(keys.iter().filter(|k| **k == keys[keys.len() - 1]).count())
    }
    fn push(&mut self, uci: &str) -> Result<()> {
        let pos = self.position()?;
        let m = uci.parse::<UciMove>()?.to_move(&pos)?;
        self.sans.push(SanPlus::from_move(pos, m).to_string());
        self.moves.push(uci.to_owned());
        Ok(())
    }
    fn finish(&mut self, v: Verdict) { self.result = Some(v); self.engine = None; }
    fn view(&self) -> Result<Value> {
        let pos = self.position()?;
        let user_turn = self.result.is_none() && pos.turn() == self.user;
        let legal: Vec<String> = if user_turn { pos.legal_moves().iter().map(|m| m.to_uci(CastlingMode::Standard).to_string()).collect() } else { vec![] };
        let result = self.result.as_ref().map(|r| match r {
            Verdict::Success(s) => json!({"outcome":"success","reason":s}), Verdict::Fail(s) => json!({"outcome":"fail","reason":s}),
            Verdict::Over(s) => json!({"outcome":"over","reason":s}), Verdict::Continue => Value::Null });
        Ok(json!({"session":self.id,"set":self.set,"drill":self.drill,"title":self.title,"goal":self.goal,"side":color_name(self.user),"fen":fen_of(&pos),"start_fen":self.start_fen,
            "moves":self.moves,"sans":self.sans,"user_moves":self.user_moves,"limit":self.limit,"moves_left":self.limit.map(|l| l.saturating_sub(self.user_moves)),
            "elo":self.elo,"skill":self.skill,"eval":self.eval,"eval_label":self.eval.map(pawns),"status":if self.result.is_some() {"done"} else {"playing"},
            "turn":if user_turn {"user"} else {"engine"},"legal":legal,"result":result,"bot":self.bot,"boss":self.bot.as_deref().is_some_and(crate::bots::is_boss),"famous":self.bot.as_deref().and_then(crate::bots::get).is_some_and(|b| !b.side.is_empty()),"left_book":self.left_book,"first_win":self.first_win}))
    }
    /// Engine reply after the user's move (or the engine's opening move). Judges the position it finds and the one it leaves.
    async fn engine_turn(&mut self, judge_user_move: bool) -> Result<()> {
        let pos = self.position()?;
        if let Some(san) = crate::bots::book_move(self.book.iter().map(String::as_str), &self.sans, now_ms()) && let Ok(m) = parse_move(&pos, &san) {
            self.push(&m)?;
            if let Some(t) = terminal(&self.position()?, self.repetitions()?) { self.finish(judge_terminal(&self.goal, self.user, t)); }
            return Ok(());
        }
        self.left_book |= !self.book.is_empty();
        let (best, score) = self.engine.as_mut().context("Session has ended")?.search(&self.start_fen, &self.moves).await?;
        self.eval = score.map(|s| -s);
        if judge_user_move {
            let v = judge_after_move(&self.goal, &pos, self.started_with_pawns, self.user_moves, self.limit, self.eval);
            if v != Verdict::Continue { self.finish(v); return Ok(()); }
        }
        self.push(&best)?;
        if let Some(t) = terminal(&self.position()?, self.repetitions()?) { self.finish(judge_terminal(&self.goal, self.user, t)); }
        Ok(())
    }
}

/// UCI, SAN, or a 4-character pawn move to the last rank (queens).
fn parse_move(pos: &Chess, text: &str) -> Result<String> {
    let clean = text.trim().trim_end_matches(['!', '?']).replace("0-0", "O-O");
    let legal = |u: &UciMove| u.to_move(pos).ok().map(|m| m.to_uci(CastlingMode::Standard).to_string());
    if let Ok(u) = clean.parse::<UciMove>() {
        if let Some(m) = legal(&u) { return Ok(m); }
        if let Ok(q) = format!("{clean}q").parse::<UciMove>() && let Some(m) = legal(&q) { return Ok(m); }
        bail!("Illegal move: {text}");
    }
    let san: SanPlus = clean.parse().map_err(|_| anyhow::anyhow!("Not a move: {text}"))?;
    Ok(san.san.to_move(pos).map_err(|_| anyhow::anyhow!("Illegal move: {text}"))?.to_uci(CastlingMode::Standard).to_string())
}

pub struct Drills { path: PathBuf, store: Mutex<Store>, sessions: Mutex<VecDeque<Arc<Mutex<Session>>>>, serial: Mutex<u64> }

impl Drills {
    pub fn load(path: PathBuf) -> Result<Self> {
        let store = if path.exists() {
            let s: Store = serde_json::from_slice(&std::fs::read(&path)?).context("Invalid drills file; kept for recovery")?;
            ensure!(s.version == 1, "Unsupported drills version");
            for set in &s.sets { for d in &set.drills { parse_fen(&d.fen)?; } }
            s
        } else { Store { version: 1, next_id: 1, ..Store::default() } };
        Ok(Self { path, store: Mutex::new(store), sessions: Mutex::new(VecDeque::new()), serial: Mutex::new(0) })
    }
    fn save(&self, s: &Store) -> Result<()> {
        crate::private_dir(self.path.parent().context("Missing drills folder")?)?;
        let tmp = self.path.with_extension("tmp"); std::fs::write(&tmp, serde_json::to_vec(s)?)?; std::fs::rename(tmp, &self.path)?; Ok(())
    }
    fn import(&self, s: &mut Store, text: &str, title: &str) -> Result<Value> {
        let parsed = parse_drills(text)?;
        let title = if !title.is_empty() { title.to_owned() } else if !parsed[0].0.is_empty() { parsed[0].0.clone() } else { "Imported drills".into() };
        // Re-importing a set keeps the history of drills that are still in it (same position, side and goal).
        let old = s.sets.iter().position(|x| x.title == title).map(|i| s.sets.remove(i));
        let set_id = old.as_ref().map(|o| o.id.clone()).unwrap_or_else(|| { let id = format!("set-{}", s.next_id); s.next_id += 1; id });
        let mut drills = vec![];
        for (_, mut d) in parsed {
            d.id = format!("drill-{}", s.next_id); s.next_id += 1;
            if let Some(o) = old.as_ref().and_then(|o| o.drills.iter().find(|o| o.fen == d.fen && o.side == d.side && o.goal == d.goal)) { d.attempts = o.attempts.clone(); }
            drills.push(d);
        }
        let n = drills.len();
        let set = Set { id: set_id, title, drills };
        let summary = set.summary();
        s.sets.push(set);
        Ok(json!({"set":summary,"imported":n}))
    }
    async fn session(&self, id: &str) -> Result<Arc<Mutex<Session>>> {
        for s in self.sessions.lock().await.iter() { if s.lock().await.id == id { return Ok(s.clone()); } }
        bail!("Drill session not found; start it again")
    }
    /// The played game as an analysis board (for the board view and `study_capture`).
    pub async fn game(&self, session: &str, id: String) -> Result<Game> {
        let s = self.session(session).await?; let s = s.lock().await;
        let mut game = Game::analysis_fen(id, &s.start_fen)?;
        for m in &s.moves { game.play_local(m)?; }
        let (you, engine) = ("You".to_owned(), "Stockfish".to_owned());
        if s.user.is_white() { game.white = you; game.black = engine; } else { game.white = engine; game.black = you; }
        game.color = Some(color_name(s.user).into());
        Ok(game)
    }

    pub async fn handle(&self, req: &Value) -> Result<Value> {
        let text = |k: &str| req[k].as_str().unwrap_or("");
        match text("cmd") {
            "drill_sets" => Ok(json!({"sets":self.store.lock().await.sets.iter().map(Set::summary).collect::<Vec<_>>()})),
            "drill_bots" => { let s = self.store.lock().await; let mut v = crate::bots::ladder(|id| s.bots.get(id).copied().unwrap_or_default()); v["record"] = json!(s.bots); Ok(v) }
            "drill_set" => {
                let s = self.store.lock().await;
                let set = s.sets.iter().find(|x| x.id == text("set")).context("Drill set not found")?;
                Ok(json!({"set":set.summary(),"drills":set.drills.iter().map(Drill::summary).collect::<Vec<_>>(),"next":set.next().map(|d| d.id.clone())}))
            }
            "drill_next" => {
                let s = self.store.lock().await;
                let set = s.sets.iter().find(|x| x.id == text("set")).context("Drill set not found")?;
                Ok(json!({"drill":set.next().map(Drill::summary)}))
            }
            "drill_import" | "drill_examples" => {
                let src = if text("cmd") == "drill_examples" { EXAMPLES.to_owned() } else if let Some(p) = req["path"].as_str() {
                    let p = std::path::Path::new(p); ensure!(std::fs::metadata(p)?.len() <= 5_000_000, "PGN exceeds 5 MB"); std::fs::read_to_string(p)?
                } else { ensure!(text("pgn").len() <= 5_000_000, "PGN exceeds 5 MB"); text("pgn").to_owned() };
                let title = if text("cmd") == "drill_examples" { "Classic endgames" } else { text("title") };
                let mut s = self.store.lock().await;
                let before = s.clone();
                let out = self.import(&mut s, &src, title).and_then(|v| { self.save(&s)?; Ok(v) });
                if out.is_err() { *s = before; }
                out
            }
            "drill_delete" => {
                let mut s = self.store.lock().await;
                let n = s.sets.len(); s.sets.retain(|x| x.id != text("set"));
                ensure!(s.sets.len() < n, "Drill set not found");
                self.save(&s)?; Ok(Value::Null)
            }
            "drill_start" => self.start(req).await,
            "drill_move" => {
                let session = self.session(text("session")).await?;
                let mut s = session.lock().await;
                ensure!(s.result.is_none(), "This drill is over; retry or pick the next one");
                let pos = s.position()?;
                ensure!(pos.turn() == s.user, "Not your turn");
                let uci = parse_move(&pos, text("notation"))?;
                s.push(&uci)?; s.user_moves += 1;
                let pos = s.position()?;
                if let Some(t) = terminal(&pos, s.repetitions()?) { let v = judge_terminal(&s.goal.clone(), s.user, t); s.finish(v); } else { s.engine_turn(true).await?; }
                self.record(&mut s).await?;
                s.view()
            }
            "drill_resign" => {
                let session = self.session(text("session")).await?;
                let mut s = session.lock().await;
                ensure!(s.result.is_none(), "This drill is already over");
                let v = if s.goal == "play" { Verdict::Over("session ended".into()) } else { Verdict::Fail("gave up".into()) };
                s.finish(v); self.record(&mut s).await?; s.view()
            }
            "drill_state" => self.session(text("session")).await?.lock().await.view(),
            "drill_close" => { let mut q = self.sessions.lock().await; let mut keep = VecDeque::new(); for s in q.drain(..) { if s.lock().await.id != text("session") { keep.push_back(s); } } *q = keep; Ok(Value::Null) }
            _ => bail!("Unknown drill command"),
        }
    }

    /// Stores the attempt of a drill session, or the result of a bot game, that has just ended (once).
    async fn record(&self, s: &mut Session) -> Result<()> {
        let Some(result) = &s.result else { return Ok(()) };
        let success = match result { Verdict::Success(_) => true, Verdict::Fail(_) => false, _ => return Ok(()) };
        let reason = match result { Verdict::Success(r) | Verdict::Fail(r) => r.clone(), _ => String::new() };
        let mut store = self.store.lock().await;
        if let Some(bot) = &s.bot {
            let r = store.bots.entry(bot.clone()).or_default();
            s.first_win = success && r[0] == 0;
            r[if success { 0 } else if reason.starts_with("only a draw") { 1 } else { 2 }] += 1;
            return self.save(&store);
        }
        let Some(drill) = &s.drill else { return Ok(()) };
        let Some(d) = store.sets.iter_mut().flat_map(|x| x.drills.iter_mut()).find(|d| &d.id == drill) else { return Ok(()) };
        d.attempts.push(Attempt { at: now_ms(), success, moves: s.user_moves, reason });
        if d.attempts.len() > 50 { d.attempts.remove(0); }
        self.save(&store)
    }

    async fn start(&self, req: &Value) -> Result<Value> {
        let text = |k: &str| req[k].as_str().unwrap_or("");
        let number = |k: &str| req[k].as_u64().filter(|n| *n > 0).map(|n| n as u32);
        let drill = if !text("drill").is_empty() {
            let s = self.store.lock().await;
            Some(s.sets.iter().flat_map(|x| x.drills.iter().map(move |d| (x.id.clone(), d))).find(|(_, d)| d.id == text("drill")).map(|(set, d)| (set, d.clone())).context("Drill not found")?)
        } else { None };
        let bot = if text("bot").is_empty() { None } else {
            let b = crate::bots::get(text("bot")).context("Unknown bot")?;
            let s = self.store.lock().await;
            ensure!(crate::bots::unlocked(b.id, |id| s.bots.get(id).copied().unwrap_or_default()), "Beat the previous bot first");
            Some(b)
        };
        let (set, d) = match (drill, bot) {
            (Some((set, d)), _) => (Some(set), d),
            (None, Some(b)) => {
                let side = match if b.side.is_empty() { text("side") } else { b.side } { "white" | "black" => if b.side.is_empty() { text("side").to_owned() } else { b.side.to_owned() }, _ => if now_ms().is_multiple_of(2) { "white".into() } else { "black".into() } };
                (None, Drill { id: String::new(), title: b.name.into(), source: String::new(), fen: fen_of(&Chess::default()), side, goal: "win".into(), moves: None, elo: b.elo, attempts: vec![] })
            }
            (None, None) => {
                let goal = if text("goal").is_empty() { "play" } else { text("goal") };
                ensure!(["win", "draw", "play"].contains(&goal), "Goal must be win, draw or play");
                let pos = parse_fen(if text("fen").is_empty() { "startpos" } else { text("fen") })?;
                (None, Drill { id: String::new(), title: if text("title").is_empty() { "Sparring".into() } else { text("title").into() }, source: String::new(), fen: fen_of(&pos), side: if text("side").is_empty() { color_name(pos.turn()).into() } else { text("side").to_lowercase() }, goal: goal.into(), moves: number("moves"), elo: None, attempts: vec![] })
            }
        };
        ensure!(d.side == "white" || d.side == "black", "Side must be white or black");
        let pos = parse_fen(&d.fen)?;
        ensure!(!pos.legal_moves().is_empty(), "This position has no legal moves");
        let (elo, skill) = (number("elo").or(d.elo), req["skill"].as_u64().map(|n| n as u32).or(bot.and_then(|b| b.skill)));
        let depth = bot.and_then(|b| b.depth);
        let user = if d.side == "white" { Color::White } else { Color::Black };
        // The bot's book lines for its colour, or for "mirror" the user's repertoire lines ("side|san …") of the side the user plays.
        let bot_side = color_name(!user);
        let book: Vec<String> = match bot {
            Some(b) if b.id == "mirror" => req["repertoire"].as_array().into_iter().flatten().filter_map(|l| l.as_str()?.strip_prefix(&format!("{}|", d.side)).map(str::to_owned)).collect(),
            Some(b) => b.book.iter().filter_map(|l| match l.split_once('|') { Some((side, line)) => (side == bot_side).then(|| line.to_owned()), None => Some(l.to_string()) }).collect(),
            None => vec![],
        };
        let mut s = Session { id: String::new(), set, drill: (!d.id.is_empty()).then(|| d.id.clone()), title: d.title.clone(), goal: d.goal.clone(), user, start_fen: d.fen.clone(), moves: vec![], sans: vec![], user_moves: 0,
            limit: number("moves").or(d.moves), elo, skill, started_with_pawns: pos.board().pawns().any(), eval: None, result: None, engine: Some(Stockfish::spawn(elo, skill, depth).await?),
            bot: bot.map(|b| b.id.to_owned()), book, first_win: false, left_book: false };
        {
            let mut n = self.serial.lock().await; *n += 1; s.id = format!("drill-session-{}", *n);
        }
        if pos.turn() != user { s.engine_turn(false).await?; }
        let view = s.view()?;
        let mut q = self.sessions.lock().await;
        q.push_back(Arc::new(Mutex::new(s)));
        while q.len() > 4 { q.pop_front(); }
        Ok(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pos(f: &str) -> Chess { parse_fen(f).unwrap() }
    #[test]
    fn parses_pgn_drills() {
        let d = parse_drills(EXAMPLES).unwrap();
        assert_eq!(d.len(), 5);
        assert_eq!((d[3].1.goal.as_str(), d[3].1.side.as_str(), d[3].1.moves), ("draw", "black", Some(40)));
        assert!(parse_drills("[Title \"x\"]\n\n*").is_err());
        assert!(parse_drills("[FEN \"8/8/8/8/8/8/8/8 w - - 0 1\"]\n\n*").is_err());
        assert!(parse_drills("[FEN \"8/8/8/4k3/8/8/2Q5/4K3 w - - 0 1\"]\n[Goal \"x\"]\n\n*").is_err());
        let two = parse_drills("[FEN \"8/8/8/4k3/8/8/2Q5/4K3 w - - 0 1\"]\n[Side \"black\"]\n\n*\n\n[FEN \"8/8/8/4k3/8/8/8/R3K3 w - - 0 1\"]\n[Elo \"1500\"]\n\n*").unwrap();
        assert_eq!((two.len(), two[0].1.side.as_str(), two[1].1.side.as_str(), two[1].1.elo), (2, "black", "white", Some(1500)));
    }
    #[test]
    fn terminal_rules() {
        assert_eq!(terminal(&pos("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1"), 1), Some(Terminal::Mate(Color::White)));
        assert_eq!(terminal(&pos("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1"), 1), Some(Terminal::Draw("stalemate")));
        assert_eq!(terminal(&pos("8/8/8/4k3/8/8/8/4K3 w - - 0 1"), 1), Some(Terminal::Draw("insufficient material")));
        assert_eq!(terminal(&pos("8/8/8/4k3/8/8/8/R3K3 w - - 100 80"), 1), Some(Terminal::Draw("fifty-move rule")));
        assert_eq!(terminal(&pos("8/8/8/4k3/8/8/8/R3K3 w - - 0 1"), 3), Some(Terminal::Draw("threefold repetition")));
        assert_eq!(terminal(&pos("8/8/8/4k3/8/8/8/R3K3 w - - 0 1"), 2), None);
    }
    #[test]
    fn judging() {
        let w = Color::White;
        assert_eq!(judge_terminal("win", w, Terminal::Mate(w)), Verdict::Success("checkmate".into()));
        assert!(matches!(judge_terminal("win", w, Terminal::Draw("stalemate")), Verdict::Fail(_)));
        assert!(matches!(judge_terminal("draw", w, Terminal::Draw("stalemate")), Verdict::Success(_)));
        assert!(matches!(judge_terminal("draw", w, Terminal::Mate(Color::Black)), Verdict::Fail(_)));
        assert!(matches!(judge_terminal("play", w, Terminal::Mate(w)), Verdict::Over(_)));
        let q = pos("8/8/8/4k3/8/8/2Q5/4K3 b - - 0 1");
        let bare = pos("8/8/8/4k3/8/8/2R5/4K3 b - - 0 1");
        // no pawns at the start: only checkmate wins, however large the eval
        assert_eq!(judge_after_move("win", &q, false, 3, Some(20), Some(9000)), Verdict::Continue);
        // pawns gone and rated +6: converted; not rated enough: keep playing
        assert!(matches!(judge_after_move("win", &bare, true, 3, Some(20), Some(650)), Verdict::Success(_)));
        assert_eq!(judge_after_move("win", &bare, true, 3, Some(20), Some(300)), Verdict::Continue);
        assert!(matches!(judge_after_move("win", &q, false, 20, Some(20), Some(900)), Verdict::Fail(_)));
        assert_eq!(judge_after_move("draw", &q, false, 5, Some(20), Some(900)), Verdict::Continue);
        assert!(matches!(judge_after_move("draw", &q, false, 20, Some(20), Some(-90)), Verdict::Success(_)));
        assert!(matches!(judge_after_move("draw", &q, false, 20, Some(20), Some(-150)), Verdict::Fail(_)));
        assert_eq!(judge_after_move("play", &q, false, 99, Some(1), Some(900)), Verdict::Continue);
    }
    #[test]
    fn status_and_next() {
        let at = |success, at| Attempt { at, success, moves: 1, reason: String::new() };
        let d = |id: &str, a: Vec<Attempt>| Drill { id: id.into(), title: id.into(), source: String::new(), fen: "startpos".into(), side: "white".into(), goal: "win".into(), moves: None, elo: None, attempts: a };
        let set = Set { id: "s".into(), title: "s".into(), drills: vec![d("new", vec![]), d("mastered", vec![at(false, 1), at(true, 2), at(true, 3)]), d("failed-new", vec![at(true, 1), at(false, 9)]), d("failed-old", vec![at(false, 5)]), d("learning", vec![at(false, 1), at(true, 2)])] };
        let st: Vec<_> = set.drills.iter().map(|x| x.status()).collect();
        assert_eq!(st, ["new", "mastered", "failed", "failed", "learning"]);
        assert_eq!(set.next().unwrap().id, "failed-old");
        let mut set = set; set.drills.retain(|x| x.id != "failed-old" && x.id != "failed-new");
        assert_eq!(set.next().unwrap().id, "new");
        set.drills.retain(|x| x.id != "new");
        assert_eq!(set.next().unwrap().id, "learning");
        set.drills.retain(|x| x.id != "learning");
        assert!(set.next().is_none());
    }
    #[test]
    fn move_parsing() {
        let p = pos("8/4P3/8/8/8/k7/8/4K3 w - - 0 1");
        assert_eq!(parse_move(&p, "e7e8").unwrap(), "e7e8q");
        assert_eq!(parse_move(&p, "e7e8n").unwrap(), "e7e8n");
        assert_eq!(parse_move(&p, "Kd1").unwrap(), "e1d1");
        assert!(parse_move(&p, "Ke5").is_err());
    }
}
