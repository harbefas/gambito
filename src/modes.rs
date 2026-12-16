//! Training modes: Woodpecker cycles, line calculation, visualization questions and thinking-checklist settings.
use crate::game::now_ms;
use crate::study::{Library, fen, normalize, parse_pgn, position};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use shakmaty::{CastlingMode, Chess, Color, Position, Role, Square, san::SanPlus, uci::UciMove};
use std::path::Path;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings { pub checklist: bool, pub checklist_required: bool, pub fade_secs: u64 }
impl Default for Settings { fn default() -> Self { Self { checklist: false, checklist_required: false, fade_secs: 10 } } }
#[derive(Clone, Serialize, Deserialize)]
struct Puzzle { fen: String, solution: Vec<String>, theme: String }
#[derive(Clone, Serialize, Deserialize)]
struct Res { puzzle: usize, ms: u64, ok: bool }
#[derive(Clone, Serialize, Deserialize)]
struct Cycle { n: usize, target_ms: Option<u64>, at: u64, total_ms: u64, results: Vec<Res> }
#[derive(Clone, Serialize, Deserialize)]
struct Set { id: String, name: String, puzzles: Vec<Puzzle>, cycles: Vec<Cycle> }
#[derive(Clone)]
struct Run { set: usize, n: usize, target_ms: Option<u64>, at: usize, ply: usize, started: u64, results: Vec<Res> }
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Training { version: u32, next_id: u64, settings: Settings, sets: Vec<Set>, #[serde(skip)] run: Option<Run> }

/// Result of one answer to a puzzle at `ply` of its solution.
struct Step { ok: bool, done: bool, ply: usize, reply: Option<(String, String)>, fen: String, expected_san: String }

fn board_at(p: &Puzzle, ply: usize) -> Result<Chess> {
    let mut pos = position(&p.fen)?;
    for uci in &p.solution[..ply] { let mv = uci.parse::<UciMove>()?.to_move(&pos)?; pos.play_unchecked(mv); }
    Ok(pos)
}
fn san_of(pos: &Chess, uci: &str) -> Result<String> { Ok(SanPlus::from_move(pos.clone(), uci.parse::<UciMove>()?.to_move(pos)?).to_string()) }
fn step(p: &Puzzle, ply: usize, notation: &str) -> Result<Step> {
    let pos = board_at(p, ply)?;
    let expected = p.solution.get(ply).context("The puzzle is already solved")?;
    let expected_san = san_of(&pos, expected)?;
    let mv = normalize(&pos, notation).with_context(|| format!("Invalid move: {}", notation.trim()))?;
    let mut after = pos.clone(); after.play_unchecked(mv);
    // Another mating move is as good as the stored one.
    if mv.to_uci(CastlingMode::Standard).to_string() != *expected && !after.is_checkmate() { return Ok(Step { ok: false, done: true, ply, reply: None, fen: fen(&pos), expected_san }); }
    if after.is_checkmate() { return Ok(Step { ok: true, done: true, ply: ply + 1, reply: None, fen: fen(&after), expected_san }); }
    let mut ply = ply + 1; let mut reply = None;
    if let Some(next) = p.solution.get(ply) { reply = Some((next.clone(), san_of(&after, next)?)); after.play_unchecked(next.parse::<UciMove>()?.to_move(&after)?); ply += 1; }
    Ok(Step { ok: true, done: ply >= p.solution.len(), ply, reply, fen: fen(&after), expected_san })
}
fn validate(p: &Puzzle) -> Result<()> { ensure!(!p.solution.is_empty(), "Puzzle has no solution"); board_at(p, p.solution.len()).map(|_| ()) }
fn side(fen: &str) -> &'static str { if fen.split_whitespace().nth(1) == Some("b") { "black" } else { "white" } }
fn summary(c: &Cycle, full: bool) -> Value {
    let correct = c.results.iter().filter(|r| r.ok).count();
    let mut v = json!({"n":c.n,"target_ms":c.target_ms,"total_ms":c.total_ms,"correct":correct,"total":c.results.len(),"accuracy":if c.results.is_empty() {0.0} else {correct as f64 / c.results.len() as f64},
        "met_target":c.target_ms.map(|t|c.total_ms<=t),"at":c.at});
    if full { v["results"] = json!(c.results); }
    v
}
/// "3.Qh5" or "3...Kg8" for the move at `ply` of a line that starts at `fen`.
fn label(fen: &str, ply: usize, san: &str) -> String {
    let parts: Vec<_> = fen.split_whitespace().collect();
    let (white, full) = (parts.get(1) != Some(&"b"), parts.get(5).and_then(|n| n.parse::<usize>().ok()).unwrap_or(1));
    let (number, is_white) = if white { (full + ply / 2, ply.is_multiple_of(2)) } else { (full + ply.div_ceil(2), ply % 2 == 1) };
    if is_white { format!("{number}.{san}") } else { format!("{number}...{san}") }
}
fn tokens(line: &str) -> Vec<&str> {
    line.split_whitespace().map(|t| if t.starts_with("0-0") { t } else { t.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.') }).filter(|t| !t.is_empty()).collect()
}
/// Plays `moves` (SAN or UCI) from `fen`: UCI and SAN of each, stopping at the first illegal one (its index is returned).
type Played = (Vec<(String, String)>, Option<usize>, Chess);
fn play_line(fen: &str, moves: &[&str]) -> Result<Played> {
    let mut pos = position(fen)?; let mut out = vec![];
    for (i, m) in moves.iter().enumerate() {
        let Ok(mv) = normalize(&pos, m) else { return Ok((out, Some(i), pos)); };
        out.push((mv.to_uci(CastlingMode::Standard).to_string(), SanPlus::from_move(pos.clone(), mv).to_string())); pos.play_unchecked(mv);
    }
    Ok((out, None, pos))
}
fn solution_of(t: &Training, studies: &Library, req: &Value) -> Result<(String, Vec<String>)> {
    if let Some(set) = req["set"].as_str() {
        let p = t.set(set)?.puzzles.get(req["puzzle"].as_u64().unwrap_or(0) as usize).context("Puzzle not found")?; return Ok((p.fen.clone(), p.solution.clone()));
    }
    if let Some(chapter) = req["chapter"].as_str() { return studies.chapter(chapter)?.line_from(req["node"].as_u64().unwrap_or(0) as usize); }
    let fen = req["fen"].as_str().context("Choose a position")?.to_owned();
    let moves: Vec<String> = match &req["solution"] { Value::Array(a) => a.iter().filter_map(|v| v.as_str()).map(str::to_owned).collect(), Value::String(s) => tokens(s).into_iter().map(str::to_owned).collect(), _ => bail!("Give the stored solution") };
    let (line, bad, _) = play_line(&fen, &moves.iter().map(String::as_str).collect::<Vec<_>>())?;
    ensure!(bad.is_none(), "The stored solution is not legal from this position");
    Ok((fen, line.into_iter().map(|(u, _)| u).collect()))
}
/// Compares a typed line with the stored solution; also returns the position after the user's legal moves.
fn calc_check(t: &Training, studies: &Library, req: &Value) -> Result<(Value, String)> {
    let (start, solution) = solution_of(t, studies, req)?;
    ensure!(!solution.is_empty(), "The stored line is empty");
    let text = req["line"].as_str().unwrap_or("");
    let words = tokens(text); ensure!(!words.is_empty(), "Type the whole line first, e.g. Rxh7+ Kxh7 Qh5+");
    ensure!(words.len() <= 60, "Line is too long");
    let (user, illegal, end) = play_line(&start, &words)?;
    let (sol, _, _) = play_line(&start, &solution.iter().map(String::as_str).collect::<Vec<_>>())?;
    let div = (0..user.len().min(sol.len())).find(|i| user[*i].0 != sol[*i].0);
    let shown = |i: usize, l: &[(String, String)]| label(&start, i, &l[i].1);
    let num = |i: usize| label(&start, i, "").split('.').next().unwrap_or("").to_owned();
    let (ok, complete, message) = if let Some(i) = div {
        let msg = if i % 2 == 1 { format!("Your line diverges at move {}: you expected {}, but {} is the critical defence", num(i), shown(i, &user).pipe_dots(), shown(i, &sol).pipe_dots()) }
            else { format!("Your line diverges at move {}: you played {}, but the stored line continues with {}", num(i), shown(i, &user), shown(i, &sol)) };
        (false, false, msg)
    } else if let Some(i) = illegal {
        (false, false, format!("{} is not legal here (move {}); nothing before it differs from the stored line", words[i], num(i)))
    } else if user.len() < sol.len() {
        (false, false, format!("Your line matches so far but stops early; the stored line continues with {}", shown(user.len(), &sol)))
    } else { (true, true, if user.len() > sol.len() { "Correct: your line matches the stored solution (extra moves are not checked)".into() } else { "Correct: your line matches the stored solution".into() }) };
    Ok((json!({"ok":ok,"complete":complete,"message":message,"diverges_at":div,"illegal_at":illegal,"line":user.iter().enumerate().map(|(i,(_,s))|label(&start,i,s)).collect::<Vec<_>>(),
        "solution":sol.iter().enumerate().map(|(i,(_,s))|label(&start,i,s)).collect::<Vec<_>>(),"start_fen":start,"final_fen":fen(&end)}), fen(&end)))
}
trait PipeDots { fn pipe_dots(self) -> String; }
impl PipeDots for String { fn pipe_dots(self) -> String { match self.split_once('.') { Some((_, rest)) => format!("…{}", rest.trim_start_matches('.')), None => self } } }

const OPERA: &str = "e4 e5 Nf3 d6 d4 Bg4 dxe5 Bxf3 Qxf3 dxe5 Bc4 Nf6 Qb3 Qe7 Nc3 c6 Bg5 b5 Nxb5 cxb5 Bxb5+ Nbd7 O-O-O Rd8 Rxd7 Rxd7 Rd1 Qe6 Bxd7+ Nxd7 Qb8+ Nxb8 Rd8#";
const PIECES: [(&str, Role); 6] = [("king", Role::King), ("queen", Role::Queen), ("rook", Role::Rook), ("bishop", Role::Bishop), ("knight", Role::Knight), ("pawn", Role::Pawn)];
fn role_name(r: Role) -> &'static str { PIECES.iter().find(|p| p.1 == r).map(|p| p.0).unwrap_or("piece") }
fn colour_name(c: Color) -> &'static str { if c == Color::White { "white" } else { "black" } }
/// "N" (white knight), "n" (black knight), "white knight" or "knight" (color not checked).
fn parse_piece(input: &str) -> Option<(Option<Color>, Role)> {
    let t = input.trim();
    if t.chars().count() == 1 { let c = t.chars().next()?; let role = Role::from_char(c)?; return Some((Some(if c.is_uppercase() { Color::White } else { Color::Black }), role)); }
    let lower = t.to_lowercase(); let words: Vec<_> = lower.split_whitespace().collect();
    let role = PIECES.iter().find(|p| words.contains(&p.0))?.1;
    Some((words.contains(&"white").then_some(Color::White).or(words.contains(&"black").then_some(Color::Black)), role))
}
fn pick(seed: u64, n: usize) -> usize { ((seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)) >> 33) as usize % n.max(1) }

impl Training {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() { return Ok(Self { version: 1, next_id: 1, ..Self::default() }); }
        let t: Self = serde_json::from_slice(&std::fs::read(path)?).context("Invalid modes file; kept for recovery")?;
        ensure!(t.version == 1, "Unsupported modes version");
        for s in &t.sets { for p in &s.puzzles { validate(p)?; } }
        Ok(t)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        crate::private_dir(path.parent().context("Missing modes folder")?)?;
        let tmp = path.with_extension("tmp"); std::fs::write(&tmp, serde_json::to_vec(self)?)?; std::fs::rename(tmp, path)?; Ok(())
    }
    fn set(&self, id: &str) -> Result<&Set> { self.sets.iter().find(|s| s.id == id).context("Puzzle set not found") }
    fn set_index(&self, id: &str) -> Result<usize> { self.sets.iter().position(|s| s.id == id).context("Puzzle set not found") }
    fn state(&self, now: u64) -> Value {
        let Some(run) = &self.run else { return json!({"active":false}) };
        let set = &self.sets[run.set]; let p = &set.puzzles[run.at];
        let fen = board_at(p, run.ply).map(|b| crate::study::fen(&b)).unwrap_or_default();
        let done: u64 = run.results.iter().map(|r| r.ms).sum();
        json!({"active":true,"set":set.id,"name":set.name,"cycle":run.n,"target_ms":run.target_ms,"index":run.at,"total":set.puzzles.len(),"fen":fen,"side":side(&p.fen),"theme":p.theme,
            "ply":run.ply,"moves_left":(p.solution.len() - run.ply).div_ceil(2),"elapsed_ms":done + now.saturating_sub(run.started),"puzzle_ms":now.saturating_sub(run.started),"correct":run.results.iter().filter(|r|r.ok).count(),"answered":run.results.len()})
    }
    fn list(&self) -> Value {
        json!({"sets":self.sets.iter().map(|s| json!({"id":s.id,"name":s.name,"count":s.puzzles.len(),"cycles":s.cycles.iter().map(|c|summary(c,false)).collect::<Vec<_>>(),
            "next_cycle":s.cycles.len() + 1,"next_target_ms":s.cycles.last().map(|c|c.total_ms / 2)})).collect::<Vec<_>>(),"settings":self.settings,"run":self.state(now_ms())})
    }
    fn import(&mut self, req: &Value, studies: &Library) -> Result<Value> {
        let mut name = req["name"].as_str().unwrap_or("").trim().to_owned();
        let found: Vec<(String, Vec<String>, String)> = if let Some(id) = req["chapter"].as_str() {
            let ch = studies.chapter(id)?; if name.is_empty() { name = format!("Chapter {id}"); } ch.puzzles()
        } else {
            let text = if let Some(path) = req["path"].as_str() {
                let path = if path.starts_with("file:") { reqwest::Url::parse(path)?.to_file_path().map_err(|_| anyhow::anyhow!("Choose a local file"))? } else { path.into() };
                ensure!(path.extension().is_some_and(|s| s.eq_ignore_ascii_case("pgn")), "Choose a .pgn file");
                if name.is_empty() { name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_owned(); }
                std::fs::read_to_string(&path).with_context(|| format!("Cannot read {}", path.display()))?
            } else { req["pgn"].as_str().context("Give a PGN, a .pgn path or a study chapter")?.to_owned() };
            parse_pgn(&text)?.iter().flat_map(|c| c.puzzles()).collect()
        };
        ensure!(!found.is_empty(), "No puzzles found: each game needs a [FEN] and a solution line");
        ensure!(found.len() <= 3000, "Import at most 3000 puzzles");
        let puzzles: Vec<Puzzle> = found.into_iter().map(|(fen, solution, theme)| Puzzle { fen, solution, theme }).collect();
        for (i, p) in puzzles.iter().enumerate() { validate(p).with_context(|| format!("Puzzle {} is invalid", i + 1))?; }
        let id = format!("wp-{}", self.next_id); self.next_id += 1;
        if name.is_empty() { name = format!("Set {}", self.sets.len() + 1); }
        let count = puzzles.len();
        self.sets.push(Set { id: id.clone(), name, puzzles, cycles: vec![] });
        Ok(json!({"set":id,"count":count,"sets":self.list()["sets"]}))
    }
    fn answer(&mut self, req: &Value, now: u64) -> Result<Value> {
        let run = self.run.as_mut().context("No cycle running; start one first")?;
        let p = &self.sets[run.set].puzzles[run.at];
        let (ok, done, expected, reply, fen_now) = if req["skip"] == true {
            (false, true, san_of(&board_at(p, run.ply)?, &p.solution[run.ply])?, None, String::new())
        } else {
            let s = step(p, run.ply, req["notation"].as_str().context("Enter a move")?)?;
            if s.ok { run.ply = s.ply; }
            (s.ok, s.done, s.expected_san, s.reply, s.fen)
        };
        let mut reply_json = json!({"correct":ok,"solved":done && ok,"expected":expected,"reply":reply.map(|(u,s)|json!({"uci":u,"san":s})),"fen":fen_now,"finished":null});
        if done {
            let ms = now.saturating_sub(run.started);
            run.results.push(Res { puzzle: run.at, ms, ok }); run.at += 1; run.ply = 0; run.started = now;
            if run.at >= self.sets[run.set].puzzles.len() {
                let run = self.run.take().unwrap();
                let c = Cycle { n: run.n, target_ms: run.target_ms, at: now, total_ms: run.results.iter().map(|r| r.ms).sum(), results: run.results };
                reply_json["finished"] = summary(&c, true); self.sets[run.set].cycles.push(c);
            }
        }
        reply_json["status"] = self.state(now);
        Ok(reply_json)
    }
    fn vis_start(&self, req: &Value, studies: &Library, now: u64) -> Result<Value> {
        let seed = req["seed"].as_u64().unwrap_or(now);
        if let Some(set) = req["set"].as_str() {
            let s = self.set(set)?; let i = req["puzzle"].as_u64().map(|i| i as usize).unwrap_or_else(|| pick(seed, s.puzzles.len()));
            let p = s.puzzles.get(i).context("Puzzle not found")?;
            return Ok(json!({"kind":"puzzle","set":set,"puzzle":i,"count":s.puzzles.len(),"fen":p.fen,"side":side(&p.fen),"theme":p.theme,"moves_left":p.solution.len().div_ceil(2)}));
        }
        let text = if let Some(m) = req["moves"].as_str() { m.to_owned() } else if let Some(pgn) = req["pgn"].as_str() {
            let (f, line) = parse_pgn(pgn)?.first().context("No game")?.line_from(0)?; ensure!(f.starts_with("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w"), "Visualization games must start from the initial position");
            line.join(" ")
        } else if let Some(c) = req["chapter"].as_str() {
            let (f, line) = studies.chapter(c)?.line_from(0)?; ensure!(f.starts_with("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w"), "Visualization games must start from the initial position");
            line.join(" ")
        } else { OPERA.to_owned() };
        let words = tokens(&text); let start = fen(&Chess::default());
        let (line, bad, _) = play_line(&start, &words)?;
        ensure!(bad.is_none(), "The move list is not legal from the initial position");
        ensure!(line.len() >= 8, "Give at least 8 moves (plies)");
        let min = req["plies"].as_u64().map(|n| n as usize).unwrap_or(6).clamp(4, line.len() - 1);
        let shown = min + pick(seed, line.len() - min); // at least one move is left for the next-move question
        let ucis: Vec<&str> = line[..shown].iter().map(|l| l.0.as_str()).collect();
        let (_, _, end) = play_line(&start, &ucis)?;
        let end_fen = fen(&end);
        let moves: Vec<String> = line[..shown].iter().enumerate().map(|(i, (_, s))| label(&start, i, s)).collect();
        // Question: next move, the square of a lone piece, or what stands on a square.
        let board = end.board();
        let mut unique = vec![];
        for color in [Color::White, Color::Black] { for role in [Role::King, Role::Queen] { let sq: Vec<Square> = board.by_color(color).intersect(board.by_role(role)).into_iter().collect(); if sq.len() == 1 { unique.push((color, role, sq[0])); } } }
        let occupied: Vec<Square> = board.occupied().into_iter().filter(|s| board.role_at(*s) != Some(Role::Pawn)).collect();
        let q = match pick(seed >> 7, 3) {
            0 if !unique.is_empty() => { let (c, r, sq) = unique[pick(seed >> 3, unique.len())]; json!({"kind":"square","prompt":format!("Which square is the {} {} on?",colour_name(c),role_name(r)),"answer":sq.to_string()}) }
            1 if !occupied.is_empty() => { let sq = occupied[pick(seed >> 5, occupied.len())]; let pc = board.piece_at(sq).unwrap(); json!({"kind":"piece_at","prompt":format!("Which piece stands on {sq}? (e.g. N = white knight, n = black knight)"),"answer":format!("{} {}",colour_name(pc.color),role_name(pc.role)),"square":sq.to_string()}) }
            _ => json!({"kind":"next","prompt":"Play the next move.","answer":line[shown].0,"answer_san":line[shown].1}),
        };
        Ok(json!({"kind":"moves","moves":moves,"text":moves.join(" "),"fen":end_fen,"question":q,"shown":shown,"total":line.len()}))
    }
    fn vis_check(&self, req: &Value) -> Result<Value> {
        let input = req["input"].as_str().unwrap_or("").trim();
        match req["kind"].as_str().unwrap_or("") {
            "puzzle" => {
                let p = self.set(req["set"].as_str().context("Choose a set")?)?.puzzles.get(req["puzzle"].as_u64().unwrap_or(0) as usize).context("Puzzle not found")?;
                let s = step(p, req["ply"].as_u64().unwrap_or(0) as usize, input)?;
                Ok(json!({"correct":s.ok,"solved":s.done && s.ok,"expected":s.expected_san,"ply":s.ply,"fen":s.fen,"reply":s.reply.map(|(u,s)|json!({"uci":u,"san":s}))}))
            }
            "square" => { let a = req["answer"].as_str().unwrap_or(""); Ok(json!({"correct":input.eq_ignore_ascii_case(a),"answer":a})) }
            "piece_at" => {
                let a = req["answer"].as_str().unwrap_or(""); let want = parse_piece(a).context("Bad stored answer")?;
                let got = parse_piece(input).context("Name a piece: N, n, or e.g. white knight")?;
                Ok(json!({"correct":got.1 == want.1 && got.0.is_none_or(|c| Some(c) == want.0),"answer":a}))
            }
            "next" => {
                let pos = position(req["fen"].as_str().context("Missing position")?)?;
                let mv = normalize(&pos, input).with_context(|| format!("Invalid move: {input}"))?;
                Ok(json!({"correct":mv.to_uci(CastlingMode::Standard).to_string() == req["answer"].as_str().unwrap_or(""),"answer":req["answer_san"]}))
            }
            _ => bail!("Unknown question kind"),
        }
    }
    /// Puzzles for a quick session: those missed in the last cycle first, then random ones from your sets.
    pub fn quick_puzzles(&self, n: usize, seed: u64) -> Vec<Value> {
        let mut all: Vec<(usize, usize, bool)> = vec![];
        for (si, s) in self.sets.iter().enumerate() { let missed: Vec<usize> = s.cycles.last().map(|c| c.results.iter().filter(|r| !r.ok).map(|r| r.puzzle).collect()).unwrap_or_default(); for pi in 0..s.puzzles.len() { all.push((si, pi, missed.contains(&pi))); } }
        let mut out = vec![]; let mut k = seed;
        while out.len() < n && !all.is_empty() {
            let pool: Vec<usize> = if all.iter().any(|a| a.2) { (0..all.len()).filter(|i| all[*i].2).collect() } else { (0..all.len()).collect() };
            k = k.wrapping_add(1); let (si, pi, _) = all.remove(pool[pick(k, pool.len())]); let (s, p) = (&self.sets[si], &self.sets[si].puzzles[pi]);
            out.push(json!({"type":"puzzle","kind":"puzzle","set":s.id,"puzzle":pi,"fen":p.fen,"side":side(&p.fen),"theme":p.theme,"moves_left":p.solution.len().div_ceil(2)}));
        }
        out
    }
    pub fn handle(&mut self, req: &Value, studies: &Library, now: u64) -> Result<Value> {
        match req["cmd"].as_str().unwrap_or("") {
            "train_wp_import" => self.import(req, studies),
            "train_wp_list" => Ok(self.list()),
            "train_wp_delete" => { let i = self.set_index(req["set"].as_str().unwrap_or(""))?; if self.run.as_ref().is_some_and(|r| r.set == i) { self.run = None; } self.sets.remove(i); if let Some(r) = self.run.as_mut().filter(|r| r.set > i) { r.set -= 1; } Ok(self.list()) }
            "train_wp_start" => {
                let i = self.set_index(req["set"].as_str().unwrap_or(""))?; let s = &self.sets[i];
                self.run = Some(Run { set: i, n: s.cycles.len() + 1, target_ms: s.cycles.last().map(|c| c.total_ms / 2), at: 0, ply: 0, started: now, results: vec![] });
                Ok(self.state(now))
            }
            "train_wp_answer" => self.answer(req, now),
            "train_wp_status" => {
                let mut v = self.state(now);
                let set = req["set"].as_str().map(str::to_owned).or_else(|| self.run.as_ref().map(|r| self.sets[r.set].id.clone()));
                if let Some(s) = set.and_then(|id| self.set(&id).ok()) { v["history"] = json!(s.cycles.iter().map(|c| summary(c, true)).collect::<Vec<_>>()); v["set_name"] = json!(s.name); }
                Ok(v)
            }
            "train_wp_stop" => { self.run = None; Ok(json!({"active":false})) }
            "train_checklist" => {
                if let Some(b) = req["checklist"].as_bool() { self.settings.checklist = b; }
                if let Some(b) = req["checklist_required"].as_bool() { self.settings.checklist_required = b; }
                if let Some(n) = req["fade_secs"].as_u64() { ensure!((1..=120).contains(&n), "Fade time must be 1-120 seconds"); self.settings.fade_secs = n; }
                Ok(json!({"settings":self.settings}))
            }
            "train_vis_start" => self.vis_start(req, studies, now),
            "train_vis_check" => self.vis_check(req),
            "train_calc_check" => Ok(calc_check(self, studies, req)?.0),
            other => bail!("Unknown command: {other}"),
        }
    }
    /// Position after the user's typed line, for the engine eval shown by `train_calc_check`.
    pub fn calc_end_fen(&self, req: &Value, studies: &Library) -> Option<String> { calc_check(self, studies, req).ok().map(|r| r.1) }
    pub fn is_mutation(cmd: &str, reply: &Value) -> bool { matches!(cmd, "train_wp_import" | "train_wp_delete" | "train_checklist") || (cmd == "train_wp_answer" && !reply["finished"].is_null()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PGN: &str = "[Event \"One\"]\n[Theme \"mate\"]\n[FEN \"6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1\"]\n\n1. Ra8# *\n\n[Event \"Two\"]\n[FEN \"r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4\"]\n\n1. Qxf7# *\n\n[Event \"Three\"]\n[FEN \"4k3/8/q7/8/8/8/8/R3K3 b - - 0 1\"]\n\n1... Qxa1+ 2. Ke2 *\n";
    fn trained() -> Training { let mut t = Training { version: 1, next_id: 1, ..Training::default() }; t.import(&json!({"pgn":PGN,"name":"Test"}), &Library::default()).unwrap(); t }
    #[test]
    fn imports_and_validates_puzzles() {
        let t = trained(); assert_eq!(t.sets[0].puzzles.len(), 3); assert_eq!(t.sets[0].puzzles[0].theme, "mate");
        assert!(Training::default().import(&json!({"pgn":"[Event \"x\"]\n[FEN \"6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1\"]\n\n1. Ra9 *"}), &Library::default()).is_err());
    }
    #[test]
    fn cycles_halve_the_target_and_record_wrong_answers() {
        let mut t = trained(); let id = t.sets[0].id.clone();
        t.handle(&json!({"cmd":"train_wp_start","set":id}), &Library::default(), 0).unwrap();
        let r = t.answer(&json!({"notation":"Ra8"}), 1000).unwrap(); assert_eq!(r["correct"], true); assert_eq!(r["solved"], true);
        let r = t.answer(&json!({"notation":"Qxf7"}), 3000).unwrap(); assert_eq!(r["correct"], true);
        let r = t.answer(&json!({"notation":"Qxa1+"}), 6000).unwrap(); assert_eq!(r["correct"], true); assert_eq!(r["reply"]["san"], "Ke2"); assert_eq!(r["finished"]["total_ms"], 6000);
        t.handle(&json!({"cmd":"train_wp_start","set":id}), &Library::default(), 10_000).unwrap();
        assert_eq!(t.state(10_000)["target_ms"], 3000);
        let r = t.answer(&json!({"notation":"Kf1"}), 10_500).unwrap(); assert_eq!(r["correct"], false); assert_eq!(r["expected"], "Ra8#");
        t.answer(&json!({"skip":true}), 10_900).unwrap();
        let r = t.answer(&json!({"notation":"Qxa1+"}), 11_000).unwrap(); assert_eq!(r["finished"]["correct"], 1); assert_eq!(r["finished"]["met_target"], true);
        assert_eq!(t.sets[0].cycles.len(), 2);
    }
    #[test]
    fn calc_reports_first_divergence() {
        let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let t = Training::default(); let s = Library::default();
        let sol = "e4 e5 Nf3 Nc6 Bb5";
        assert_eq!(calc_check(&t, &s, &json!({"fen":fen,"solution":sol,"line":"1.e4 e5 2.Nf3 Nc6 3.Bb5"})).unwrap().0["ok"], true);
        let r = calc_check(&t, &s, &json!({"fen":fen,"solution":sol,"line":"e4 e5 Nf3 Nf6"})).unwrap().0;
        assert_eq!(r["diverges_at"], 3); assert!(r["message"].as_str().unwrap().contains("diverges at move 2: you expected …Nf6, but …Nc6 is the critical defence"), "{}", r["message"]);
        let r = calc_check(&t, &s, &json!({"fen":fen,"solution":sol,"line":"e4 Kg7"})).unwrap().0; assert_eq!(r["illegal_at"], 1); assert_eq!(r["ok"], false);
        let r = calc_check(&t, &s, &json!({"fen":fen,"solution":sol,"line":"e4 e5"})).unwrap().0; assert_eq!(r["complete"], false); assert!(r["message"].as_str().unwrap().contains("continues with 2.Nf3"), "{}", r["message"]);
        let r = calc_check(&t, &s, &json!({"fen":fen,"solution":sol,"line":"d4 e5"})).unwrap().0; assert!(r["message"].as_str().unwrap().contains("you played 1.d4, but the stored line continues with 1.e4"));
    }
    #[test]
    fn visualization_questions() {
        let t = trained();
        for seed in 0..40 {
            let v = t.vis_start(&json!({"seed":seed}), &Library::default(), 0).unwrap();
            let q = &v["question"]; let a = q["answer"].as_str().unwrap();
            let kind = q["kind"].as_str().unwrap();
            let input = if kind == "next" { q["answer_san"].as_str().unwrap().to_owned() } else { a.to_owned() };
            let c = t.vis_check(&json!({"kind":kind,"answer":a,"answer_san":q["answer_san"],"input":input,"fen":v["fen"]})).unwrap(); assert_eq!(c["correct"], true, "{v}");
        }
        assert!(parse_piece("N").unwrap().0 == Some(Color::White) && parse_piece("black rook").unwrap().1 == Role::Rook);
    }
}
