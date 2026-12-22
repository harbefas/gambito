//! Training assessment: mistake taxonomy for your own games, monthly stats, position tests and stage progress.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Position, Role, attacks, fen::Fen, san::SanPlus, uci::UciMove};
use std::{collections::BTreeMap, path::{Path, PathBuf}};
use crate::game::{Game, now_ms};
const DAY: u64 = 86_400_000;
pub const CATEGORIES: [&str; 7] = ["tactic-missed", "blunder", "calculation", "plan", "endgame", "opening", "time"];
pub const AREAS: [&str; 5] = ["tactics", "calculation", "strategy", "endgame", "opening"];
const STAGES: [&str; 6] = ["Fundamentos", "Tática sólida e repertório", "Estratégia e cálculo", "Expert", "Mestre", "GM"];

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Store {
    version: u32,
    stage: u8,
    next_id: u64,
    mistakes: Vec<Mistake>,
    tests: Vec<Test>,
    attempts: Vec<Attempt>,
    run: Option<Run>,
    activity: Vec<Act>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Mistake { id: String, game: String, ply: usize, at: u64, white: String, black: String, color: String, fen: String, san: String, best: String, line: String, judgment: String, loss_cp: i64, phase: String, suggested: String, tag: String,
    /// Tactical motif of the best line (a Lichess puzzle theme, "" = none); `level` 0-3 correct reviews in a row (3 = fixed), `due` next review.
    #[serde(default)] motif: String, #[serde(default)] level: u8, #[serde(default)] due: u64,
    /// The opponent's best line after the played move, and its motif: the tactic the move allowed.
    #[serde(default)] refutation: String, #[serde(default)] allowed: String }
/// Days between reviews of a mistake by level; level 3 means fixed.
const OWN_INTERVALS: [u64; 3] = [0, 3, 7];
#[derive(Clone, Serialize, Deserialize)]
struct Test { id: String, name: String, positions: Vec<Pos> }
#[derive(Clone, Serialize, Deserialize)]
struct Pos { title: String, fen: String, area: String, answers: Vec<String>, san: Vec<String>, limit: Option<u64> }
#[derive(Clone, Serialize, Deserialize)]
struct Attempt { id: String, test: String, name: String, at: u64, secs: u64, areas: BTreeMap<String, (u32, u32)> }
#[derive(Clone, Serialize, Deserialize)]
struct Run { test: String, started: u64, shown: u64, results: Vec<Done> }
#[derive(Clone, Serialize, Deserialize)]
struct Done { area: String, correct: bool, secs: u64 }
#[derive(Clone, Serialize, Deserialize)]
struct Act { id: String, kind: String, at: u64 }

fn position(fen: &str) -> Result<Chess> { Ok(fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?) }
fn side(pos: &Chess) -> Color { pos.turn() }
fn value(role: Role) -> i64 { match role { Role::Pawn => 1, Role::Knight | Role::Bishop => 3, Role::Rook => 5, Role::Queen => 9, Role::King => 0 } }
fn material(pos: &Chess, color: Color) -> i64 { let b = pos.board(); Role::ALL.iter().map(|r| value(*r) * (b.by_role(*r) & b.by_color(color)).count() as i64).sum() }
fn pieces(pos: &Chess, color: Color) -> usize { pos.board().by_color(color).count() }
fn phase(pos: &Chess, ply: usize) -> &'static str { if pieces(pos, Color::White) <= 6 && pieces(pos, Color::Black) <= 6 { "endgame" } else if ply < 20 { "opening" } else { "middlegame" } }
/// Material the mover gains along the engine's best line (pawns), capped to 8 plies.
fn swing(pos: &Chess, line: &str) -> i64 {
    let me = side(pos); let start = material(pos, me) - material(pos, !me); let mut p = pos.clone();
    for san in line.split_whitespace().take(8) {
        let Ok(s) = san.trim_end_matches(['!', '?']).parse::<SanPlus>() else { break };
        let Ok(m) = s.san.to_move(&p) else { break }; p.play_unchecked(m);
    }
    material(&p, me) - material(&p, !me) - start
}
/// First guess for the category; the user confirms or changes it.
fn suggest(pos: &Chess, ply: usize, line: &str, judgment: &str) -> &'static str {
    match phase(pos, ply) { "endgame" => "endgame", "opening" => "opening", _ if swing(pos, line) >= 2 => "tactic-missed", _ if judgment == "Blunder" => "blunder", _ => "calculation" }
}
/// Tactical motif of the engine's best line from `pos` as a Lichess puzzle theme (so it maps to the course concepts), "" for a quiet move.
/// Mate (with the album pattern when one fits), then, when the line wins 2+ pawns of material: fork, pin, skewer, hanging piece.
fn motif(pos: &Chess, line: &str) -> &'static str {
    let me = side(pos); let (mut p, mut first) = (pos.clone(), None);
    for san in line.split_whitespace().take(12) {
        let Some(m) = san.trim_end_matches(['!', '?']).parse::<SanPlus>().ok().and_then(|s| s.san.to_move(&p).ok()) else { break };
        if first.is_none() { first = Some(m); }
        p.play_unchecked(m);
        if p.is_checkmate() { break; }
    }
    let Some(m) = first else { return "" };
    if p.is_checkmate() && p.turn() != me {
        return match crate::ach::mate_patterns(&p).first().copied() { Some("mate-backrank") => "backRankMate", Some("mate-smothered") => "smotheredMate", Some("mate-arabian") => "arabianMate",
            Some("mate-opera") => "operaMate", Some("mate-anastasia") => "anastasiaMate", Some("mate-boden") => "bodenMate", _ => "mate" };
    }
    if swing(pos, line) < 2 { return ""; }
    let mut after = pos.clone(); after.play_unchecked(m);
    let (b, to) = (after.board(), m.to());
    let theirs = b.attacks_from(to) & b.by_color(!me);
    let big = |r: Role| r == Role::King || value(r) >= 3;
    if theirs.into_iter().filter(|sq| b.role_at(*sq).is_some_and(big)).count() >= 2 { return "fork"; }
    if let Some(slider) = b.role_at(to).filter(|r| matches!(r, Role::Bishop | Role::Rook | Role::Queen)) {
        for s1 in theirs {
            let xray = attacks::attacks(to, slider.of(me), b.occupied().without(s1)) & b.by_color(!me);
            let Some(s2) = xray.into_iter().find(|s2| attacks::between(to, *s2).contains(s1)) else { continue };
            let (Some(r1), Some(r2)) = (b.role_at(s1), b.role_at(s2)) else { continue };
            if r1 == Role::King || (value(r1) > value(r2) && value(r2) >= 3) { return "skewer"; }
            if r2 == Role::King || value(r2) > value(r1) { return "pin"; }
        }
    }
    if m.is_capture() && pos.board().attacks_to(to, !me, pos.board().occupied()).is_empty() { return "hangingPiece"; }
    ""
}
pub fn motif_name(theme: &str) -> &'static str {
    match theme { "fork" => "Fork", "pin" => "Pin", "skewer" => "Skewer", "hangingPiece" => "Hanging piece", "mate" => "Checkmate", "backRankMate" => "Back-rank mate", "smotheredMate" => "Smothered mate",
        "arabianMate" => "Arabian mate", "operaMate" => "Opera mate", "anastasiaMate" => "Anastasia's mate", "bodenMate" => "Boden's mate", _ => "" }
}
/// One analysed move of the user's: `pos` before it, `entry` its Lichess analysis, `before` the eval before it (centipawns, White's view).
#[allow(clippy::too_many_arguments)]
fn mistake(game: &str, ply: usize, at: u64, white: &str, black: &str, color: &str, pos: &Chess, played: &shakmaty::Move, entry: &Value, before: Option<i64>) -> Mistake {
    let cp = |e: &Value| e["mate"].as_i64().map(|m| m.signum() * (10_000 - m.abs().min(100))).or(e["eval"].as_i64().or(e["cp"].as_i64()));
    let san_of = |m: shakmaty::Move| SanPlus::from_move(pos.clone(), m).to_string();
    let best = entry["best"].as_str().and_then(|b| b.parse::<UciMove>().ok()).and_then(|u| u.to_move(pos).ok()).map(san_of).unwrap_or_default();
    let line = entry["variation"].as_str().map(str::to_owned).unwrap_or_else(|| best.clone());
    let w = ply % 2 == 0;
    let loss = match (before, cp(entry)) { (Some(b), Some(a)) => (if w { b - a } else { a - b }).clamp(0, 1000), _ => 0 };
    let judgment = entry["judgment"]["name"].as_str().unwrap_or("Mistake").to_owned();
    let refutation = entry["refutation"].as_str().unwrap_or("").to_owned();
    let mut after = pos.clone(); after.play_unchecked(*played);
    let mut m = Mistake { id: format!("{game}:{ply}"), game: game.into(), ply, at, white: white.into(), black: black.into(), color: color.into(), fen: Fen::from_position(pos, EnPassantMode::Legal).to_string(),
        san: san_of(*played), suggested: suggest(pos, ply, &line, &judgment).into(), phase: phase(pos, ply).into(), motif: motif(pos, &line).into(), best, line, judgment, loss_cp: loss, tag: String::new(), level: 0, due: 0,
        allowed: motif(&after, &refutation).into(), refutation };
    m.suggested = suggest_motif(&m).into();
    m
}
/// The suggested category once motifs are known: a missed tactic, or a move that allowed one, before the phase heuristics.
fn suggest_motif(m: &Mistake) -> &str { if !m.motif.is_empty() { "tactic-missed" } else if !m.allowed.is_empty() { "blunder" } else { &m.suggested } }
fn eval_cp(e: &Value) -> Option<i64> { e["mate"].as_i64().map(|m| m.signum() * (10_000 - m.abs().min(100))).or(e["eval"].as_i64().or(e["cp"].as_i64())) }
/// The user's inaccuracies, mistakes and blunders from a finished game with Lichess analysis.
fn extract(game: &Game) -> Vec<Mistake> {
    let (Some(color), Some(analysis)) = (game.color.as_deref(), &game.lichess_analysis) else { return vec![] };
    let (Some(entries), Ok(fens)) = (analysis["moves"].as_array(), game.fens()) else { return vec![] };
    let mut out = vec![];
    for (ply, entry) in entries.iter().enumerate().take(game.moves.len()) {
        if entry["judgment"].is_null() || (ply % 2 == 0) != (color == "white") { continue; }
        let (Ok(pos), Some(uci)) = (position(&fens[ply]), game.moves.get(ply)) else { continue };
        let Some(played) = uci.parse::<UciMove>().ok().and_then(|u| u.to_move(&pos).ok()) else { continue };
        let before = if ply == 0 { Some(20) } else { eval_cp(&entries[ply - 1]) };
        let mut m = mistake(&game.id, ply, game.updated_ms, &game.white, &game.black, color, &pos, &played, entry, before);
        m.fen = fens[ply].clone(); out.push(m);
    }
    out
}
/// The user's mistakes and blunders from a game of the Lichess export (`evals=true`, standard chess with server analysis).
pub fn from_lichess(g: &Value, user: &str) -> Vec<Mistake> {
    let (Some(id), Some(entries)) = (g["id"].as_str(), g["analysis"].as_array()) else { return vec![] };
    if g["variant"].as_str().is_some_and(|v| v != "standard") { return vec![]; }
    let name = |c: &str| g["players"][c]["user"]["name"].as_str().unwrap_or("").to_owned();
    let (white, black) = (name("white"), name("black"));
    let color = if white.eq_ignore_ascii_case(user) { "white" } else if black.eq_ignore_ascii_case(user) { "black" } else { return vec![] };
    let at = g["lastMoveAt"].as_u64().or(g["createdAt"].as_u64()).unwrap_or(0);
    let (mut pos, mut out) = (Chess::default(), vec![]);
    for (ply, san) in g["moves"].as_str().unwrap_or("").split_whitespace().enumerate() {
        let Some(played) = san.parse::<SanPlus>().ok().and_then(|s| s.san.to_move(&pos).ok()) else { break };
        if let Some(entry) = entries.get(ply) && (ply % 2 == 0) == (color == "white") && matches!(entry["judgment"]["name"].as_str(), Some("Mistake" | "Blunder")) {
            let before = if ply == 0 { Some(20) } else { entries.get(ply - 1).and_then(eval_cp) };
            out.push(mistake(id, ply, at, &white, &black, color, &pos, &played, entry, before));
        }
        pos.play_unchecked(played);
    }
    out
}
fn finished(game: &Game) -> bool { !matches!(game.status.as_str(), "started" | "created") }
fn parse_move(pos: &Chess, notation: &str) -> Result<String> {
    let clean = notation.trim().trim_end_matches(['!', '?']).replace("0-0", "O-O");
    let mv = if let Ok(u) = clean.parse::<UciMove>() { u.to_move(pos)? } else { clean.parse::<SanPlus>()?.san.to_move(pos)? };
    Ok(mv.to_uci(CastlingMode::Standard).to_string())
}
fn show(test: &Test, i: usize, run: &Run) -> Value {
    let p = &test.positions[i];
    json!({"index": i, "total": test.positions.len(), "fen": p.fen, "side": if p.fen.split(' ').nth(1) == Some("b") {"black"} else {"white"}, "area": p.area, "title": p.title, "limit": p.limit, "test": test.name, "done": run.results.len()})
}
fn score(areas: &BTreeMap<String, (u32, u32)>) -> Value { json!(areas.iter().map(|(a, (c, t))| (a.clone(), json!({"correct": c, "total": t}))).collect::<serde_json::Map<_, _>>()) }

impl Store {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() { return Ok(Self { version: 1, stage: 1, next_id: 1, ..Self::default() }); }
        let mut s: Self = serde_json::from_slice(&std::fs::read(path)?).context("Invalid training file; kept for recovery")?;
        ensure!(s.version == 1, "Unsupported training version");
        for m in s.mistakes.iter_mut() {
            if m.motif.is_empty() && m.allowed.is_empty() && let Ok(pos) = position(&m.fen) { m.motif = motif(&pos, &m.line).into(); }
            m.suggested = suggest_motif(m).into();
        }
        Ok(s)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        crate::private_dir(path.parent().context("Missing data folder")?)?;
        let tmp = path.with_extension("tmp"); std::fs::write(&tmp, serde_json::to_vec(self)?)?; std::fs::rename(tmp, path)?; Ok(())
    }
    fn id(&mut self, prefix: &str) -> String { let id = format!("{prefix}-{}", self.next_id); self.next_id += 1; id }
    /// Remembers your finished games, solved puzzles and their mistakes, so they outlive the game list.
    fn scan(&mut self, games: &[Game]) {
        for g in games.iter().filter(|g| finished(g) && !g.analysis) {
            let kind = if g.puzzle.is_some() { if g.status == "solved" { "puzzle" } else { continue } } else if g.color.is_some() { "game" } else { continue };
            if !self.activity.iter().any(|a| a.id == g.id) { self.activity.push(Act { id: g.id.clone(), kind: kind.into(), at: g.updated_ms }); }
            for m in extract(g) { if !self.mistakes.iter().any(|x| x.id == m.id) { self.mistakes.push(m); } }
        }
        self.activity.sort_by_key(|a| a.at); let n = self.activity.len(); if n > 5000 { self.activity.drain(..n - 5000); }
    }
    /// Mistakes found in synced Lichess games; the number of new ones.
    pub fn absorb(&mut self, found: Vec<Mistake>) -> usize {
        let n = self.mistakes.len();
        for m in found { if !self.mistakes.iter().any(|x| x.id == m.id) { self.mistakes.push(m); } }
        self.mistakes.len() - n
    }
    /// Tactical mistakes from the user's games that are due (fixed after three correct reviews in a row): find the tactic that was missed,
    /// or, when the move allowed one, play the opponent's side and find the tactic it allowed.
    pub fn quick_own(&self, n: usize, now: u64) -> Vec<Value> {
        let mut due: Vec<&Mistake> = self.mistakes.iter().filter(|m| (!m.motif.is_empty() || !m.allowed.is_empty()) && m.level < 3 && m.due <= now).collect();
        due.sort_by_key(|m| (m.due, std::cmp::Reverse(m.loss_cp)));
        due.into_iter().filter_map(|m| {
            let pos = position(&m.fen).ok()?;
            let opponent = if m.color == "white" { &m.black } else { &m.white };
            if !m.motif.is_empty() {
                let answer = parse_move(&pos, &m.best).ok()?;
                return Some(json!({"type":"position","fen":m.fen,"side":m.color,"title":format!("Your game vs {opponent}: {} you missed", motif_name(&m.motif).to_lowercase()),"area":"tactics","answer":answer,"answer_san":m.best,"mistake":m.id,"played":m.san,"own":true}));
            }
            let played = m.san.parse::<SanPlus>().ok()?.san.to_move(&pos).ok()?;
            let mut after = pos.clone(); after.play_unchecked(played);
            let last = played.to_uci(CastlingMode::Standard).to_string();
            let first = m.refutation.split_whitespace().next()?; let answer = parse_move(&after, first).ok()?;
            let fen = shakmaty::fen::Fen::from_position(&after, EnPassantMode::Legal).to_string();
            Some(json!({"type":"position","fen":fen,"side":if m.color == "white" {"black"} else {"white"},"title":format!("Your game vs {opponent}: you played {}?, find the {} it allowed", m.san, motif_name(&m.allowed).to_lowercase()),"area":"tactics","answer":answer,"answer_san":first,"mistake":m.id,"own":true,"last":last}))
        }).take(n).collect()
    }
    /// Result of reviewing one of the user's mistakes; `fixed` once it is answered right three times in a row.
    fn own_review(&mut self, id: &str, ok: bool, now: u64) -> Result<Value> {
        let m = self.mistakes.iter_mut().find(|m| m.id == id).context("Mistake not found")?;
        let was = m.level;
        m.level = if ok { (m.level + 1).min(3) } else { 0 };
        if m.level < 3 { m.due = now + OWN_INTERVALS[m.level as usize] * DAY + if ok { 0 } else { DAY }; }
        Ok(json!({"id": id, "level": m.level, "fixed": was < 3 && m.level == 3, "correct": ok}))
    }
    /// Motifs of the tactical mistakes not fixed yet (missed, or else allowed), by count.
    pub fn weak_themes(&self) -> BTreeMap<String, u32> {
        let mut by = BTreeMap::new();
        for m in self.mistakes.iter().filter(|m| m.level < 3) {
            let theme = if m.motif.is_empty() { &m.allowed } else { &m.motif };
            if !theme.is_empty() { *by.entry(theme.clone()).or_default() += 1; }
        }
        by
    }
    /// Missed motifs in the user's games: (theme, count, fixed), most frequent first.
    pub fn motifs(&self) -> Value {
        let mut by: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
        for m in self.mistakes.iter() {
            let theme = if m.motif.is_empty() { &m.allowed } else { &m.motif }; if theme.is_empty() { continue; }
            let e = by.entry(theme).or_default(); e.0 += 1; if m.level >= 3 { e.1 += 1; }
        }
        let mut rows: Vec<Value> = by.into_iter().map(|(t, (n, f))| json!({"theme": t, "name": motif_name(t), "count": n, "fixed": f})).collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r["count"].as_u64()));
        json!(rows)
    }
    /// Background log update; true when something new was recorded.
    pub fn record(&mut self, games: &[Game]) -> bool { let n = (self.activity.len(), self.mistakes.len()); self.scan(games); n != (self.activity.len(), self.mistakes.len()) }
    fn mistakes_in(&self, days: u64) -> Vec<&Mistake> { let since = now_ms().saturating_sub(days * DAY); self.mistakes.iter().filter(|m| days == 0 || m.at >= since).collect() }
    fn stats(&self, days: u64) -> Value {
        let list = self.mistakes_in(days);
        let mut cat: BTreeMap<&str, (u32, i64)> = BTreeMap::new(); let mut ph: BTreeMap<&str, (u32, i64)> = BTreeMap::new();
        for m in &list {
            let c = cat.entry(if m.tag.is_empty() { "untagged" } else { &m.tag }).or_default(); c.0 += 1; c.1 += m.loss_cp;
            let p = ph.entry(&m.phase).or_default(); p.0 += 1; p.1 += m.loss_cp;
        }
        let rows = |m: BTreeMap<&str, (u32, i64)>, key: &str| m.into_iter().map(|(k, (n, l))| json!({key: k, "count": n, "loss_cp": l})).collect::<Vec<_>>();
        json!({"days": days, "total": list.len(), "loss_cp": list.iter().map(|m| m.loss_cp).sum::<i64>(), "untagged": list.iter().filter(|m| m.tag.is_empty()).count(), "by_category": rows(cat, "tag"), "by_phase": rows(ph, "phase")})
    }
    fn volume(&self, reviews: &[u64]) -> Value {
        let now = now_ms(); let week = |from: u64, to: u64, f: &dyn Fn(&Act) -> bool| self.activity.iter().filter(|a| f(a) && a.at + from * DAY <= now && a.at + to * DAY > now).count();
        let rev = |from: u64, to: u64| reviews.iter().filter(|a| **a + from * DAY <= now && **a + to * DAY > now).count();
        let w = |from, to| json!({"games": week(from, to, &|a| a.kind == "game"), "puzzles": week(from, to, &|a| a.kind == "puzzle"), "reviews": rev(from, to)});
        json!({"this_week": w(0, 7), "last_week": w(7, 14)})
    }
    fn import(&mut self, req: &Value) -> Result<Value> {
        let pgn = if let Some(p) = req["pgn"].as_str() { p.to_owned() } else {
            let path = PathBuf::from(req["path"].as_str().context("Give a .pgn path")?);
            ensure!(path.extension().is_some_and(|s| s.eq_ignore_ascii_case("pgn")), "Choose a .pgn file");
            ensure!(std::fs::metadata(&path)?.len() <= 5_000_000, "PGN exceeds 5 MB");
            std::fs::read_to_string(&path)?
        };
        let fallback = req["name"].as_str().map(str::to_owned).or_else(|| req["path"].as_str().and_then(|p| Path::new(p).file_stem()).map(|s| s.to_string_lossy().into_owned())).unwrap_or_else(|| "Test".into());
        let mut groups: BTreeMap<String, Vec<Pos>> = BTreeMap::new();
        for (n, ch) in crate::study::parse_pgn(&pgn)?.iter().enumerate() {
            let fen = ch.header("FEN").with_context(|| format!("Game {}: missing [FEN]", n + 1))?;
            position(fen)?;
            let area = ch.header("Area").unwrap_or("").to_lowercase(); ensure!(AREAS.contains(&area.as_str()), "Game {}: [Area] must be one of {}", n + 1, AREAS.join(", "));
            let moves = ch.root_moves(); ensure!(!moves.is_empty(), "Game {}: no solution move", n + 1);
            let mut san = vec![]; for (_, s) in &moves { san.push(s.clone()); }
            let title = ch.header("Event").filter(|e| *e != "?").map(str::to_owned).unwrap_or_else(|| format!("Position {}", n + 1));
            let limit = ch.header("TimeLimit").and_then(|t| t.parse().ok());
            groups.entry(ch.header("Test").unwrap_or(&fallback).to_owned()).or_default().push(Pos { title, fen: fen.into(), area, answers: moves.into_iter().map(|m| m.0).collect(), san, limit });
        }
        let mut names = vec![];
        for (name, positions) in groups {
            self.tests.retain(|t| t.name != name); let id = self.id("test"); names.push(json!({"id": id, "name": name, "positions": positions.len()}));
            self.tests.push(Test { id, name, positions });
        }
        Ok(json!({"imported": names}))
    }
    /// Single-answer test positions for a quick session.
    pub fn quick_positions(&self, n: usize, seed: u64) -> Vec<Value> {
        let mut all: Vec<&Pos> = self.tests.iter().flat_map(|t| t.positions.iter()).filter(|p| p.answers.len() == 1 && p.san.len() == 1).collect(); let mut out = vec![]; let mut k = seed;
        while out.len() < n && !all.is_empty() {
            k = k.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); let p = all.remove((k >> 33) as usize % all.len());
            out.push(json!({"type":"position","fen":p.fen,"side":if p.fen.split(' ').nth(1) == Some("b") {"black"} else {"white"},"title":p.title,"area":p.area,"answer":p.answers[0],"answer_san":p.san[0]}));
        }
        out
    }
    fn test_by(&self, key: &str) -> Result<&Test> { self.tests.iter().find(|t| t.id == key || t.name == key).context("Test not found") }
    fn start(&mut self, key: &str) -> Result<Value> {
        let test = self.test_by(key)?.clone(); ensure!(!test.positions.is_empty(), "Test is empty");
        let run = Run { test: test.id.clone(), started: now_ms(), shown: now_ms(), results: vec![] };
        let v = json!({"position": show(&test, 0, &run)}); self.run = Some(run); Ok(v)
    }
    fn answer(&mut self, notation: &str) -> Result<Value> {
        let mut run = self.run.clone().context("No test in progress")?; let test = self.test_by(&run.test)?.clone();
        let i = run.results.len(); let p = &test.positions[i];
        let (given, legal) = if notation.trim().is_empty() { (String::new(), true) } else { match parse_move(&position(&p.fen)?, notation) { Ok(u) => (u, true), Err(_) => (String::new(), false) } };
        ensure!(legal, "Illegal or unreadable move: {}", notation.trim());
        let now = now_ms(); let secs = (now - run.shown) / 1000;
        let late = p.limit.is_some_and(|l| secs > l); let correct = !given.is_empty() && !late && p.answers.contains(&given);
        run.results.push(Done { area: p.area.clone(), correct, secs });
        let mut reply = json!({"correct": correct, "timed_out": late, "expected": p.san, "secs": secs});
        if run.results.len() < test.positions.len() { run.shown = now; reply["position"] = show(&test, run.results.len(), &run); self.run = Some(run); }
        else {
            let mut areas: BTreeMap<String, (u32, u32)> = BTreeMap::new();
            for r in &run.results { let a = areas.entry(r.area.clone()).or_default(); a.1 += 1; a.0 += r.correct as u32; }
            let id = self.id("attempt"); reply["attempt"] = json!({"id": id, "test": test.name, "areas": score(&areas), "correct": run.results.iter().filter(|r| r.correct).count(), "total": run.results.len()});
            self.attempts.push(Attempt { id, test: test.id, name: test.name, at: now, secs: (now - run.started) / 1000, areas }); self.run = None;
        }
        Ok(reply)
    }
    fn latest_areas(&self) -> Value {
        let mut out = serde_json::Map::new();
        for a in &self.attempts { for (area, (c, t)) in &a.areas { out.insert(area.clone(), json!({"correct": c, "total": t, "at": a.at, "test": a.name})); } }
        Value::Object(out)
    }
    pub fn handle(&mut self, req: &Value, games: &[Game], reviews: &[u64]) -> Result<Value> {
        let cmd = req["cmd"].as_str().unwrap_or("");
        let days = req["days"].as_u64().unwrap_or(30).min(3650);
        match cmd {
            "train_mistakes" => {
                self.scan(games);
                let (tag, phase, game) = (req["tag"].as_str().unwrap_or(""), req["phase"].as_str().unwrap_or(""), req["game"].as_str().unwrap_or(""));
                let mut list: Vec<_> = self.mistakes_in(req["days"].as_u64().unwrap_or(0)).into_iter().filter(|m| (tag.is_empty() || m.tag == tag || (tag == "untagged" && m.tag.is_empty())) && (phase.is_empty() || m.phase == phase) && (game.is_empty() || m.game == game)).collect();
                list.sort_by(|a, b| b.at.cmp(&a.at).then(a.ply.cmp(&b.ply)));
                // UCI of the played and the better move, for the board arrows.
                let rows: Vec<Value> = list.iter().map(|m| {
                    let uci = |san: &str| position(&m.fen).ok().and_then(|p| parse_move(&p, san).ok());
                    let mut v = json!(m); v["played_uci"] = json!(uci(&m.san)); v["best_uci"] = json!(uci(&m.best)); v
                }).collect();
                Ok(json!({"mistakes": rows, "categories": CATEGORIES, "motifs": self.motifs()}))
            }
            "train_tag_mistake" => {
                let tag = req["tag"].as_str().unwrap_or(""); ensure!(tag.is_empty() || CATEGORIES.contains(&tag), "Category must be one of {}", CATEGORIES.join(", "));
                let id = req["id"].as_str().context("Choose a mistake")?; let m = self.mistakes.iter_mut().find(|m| m.id == id).context("Mistake not found")?;
                m.tag = tag.into(); Ok(json!({"mistake": m}))
            }
            "train_stats" => { self.scan(games); Ok(json!({"stats": self.stats(days)})) }
            "train_own_review" => self.own_review(req["id"].as_str().context("Choose a mistake")?, req["ok"] == true, now_ms()),
            "train_stage_set" => { let s = req["stage"].as_u64().unwrap_or(0); ensure!((1..=6).contains(&s), "Stage is 1 to 6"); self.stage = s as u8; Ok(json!({"stage": s, "name": STAGES[s as usize - 1]})) }
            "train_progress" => {
                self.scan(games); let stage = self.stage.clamp(1, 6) as usize;
                Ok(json!({"stage": stage, "stage_name": STAGES[stage - 1], "stages": STAGES, "areas": self.latest_areas(), "stats": self.stats(30), "volume": self.volume(reviews), "tests": self.tests.len(), "areas_list": AREAS}))
            }
            "train_test_import" => self.import(req),
            "train_test_list" => Ok(json!({"tests": self.tests.iter().map(|t| json!({"id": t.id, "name": t.name, "positions": t.positions.len(), "areas": t.positions.iter().map(|p| p.area.clone()).collect::<std::collections::BTreeSet<_>>(), "attempts": self.attempts.iter().filter(|a| a.test == t.id).count()})).collect::<Vec<_>>(), "run": self.run})),
            "train_test_start" => self.start(req["test"].as_str().context("Choose a test")?),
            "train_test_answer" => self.answer(req["move"].as_str().unwrap_or("")),
            "train_test_results" => {
                let key = req["test"].as_str().unwrap_or("");
                let list: Vec<_> = self.attempts.iter().rev().filter(|a| key.is_empty() || a.test == key || a.name == key).take(50).map(|a| json!({"id": a.id, "test": a.name, "at": a.at, "secs": a.secs, "areas": score(&a.areas)})).collect();
                Ok(json!({"attempts": list}))
            }
            _ => bail!("Unknown training command"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn game(color: &str) -> Game {
        let mut g = Game::local("g1".into()); g.status = "resign".into(); g.color = Some(color.into());
        g.moves = ["e2e4", "e7e5", "d1h5", "b8c6", "f1c4", "g8f6"].map(String::from).to_vec();
        g.lichess_analysis = Some(json!({"moves": [{"eval": 20}, {"eval": 20}, {"eval": 10}, {"eval": 30}, {"eval": 40}, {"mate": 1, "best": "d7d6", "variation": "d6 Qxf7#", "judgment": {"name": "Blunder", "comment": "Blunder."}}]}));
        g
    }
    #[test]
    fn extracts_only_own_moves_with_loss_and_phase() {
        let m = extract(&game("black")); assert_eq!(m.len(), 1);
        assert_eq!((m[0].ply, m[0].san.as_str(), m[0].best.as_str(), m[0].phase.as_str(), m[0].suggested.as_str()), (5, "Nf6", "d6", "opening", "opening"));
        assert_eq!(m[0].loss_cp, 1000, "capped");
    }
    #[test]
    fn suggests_tactic_when_best_line_wins_material() {
        let pos = position("rnb1kbnr/pppp1ppp/8/8/3q4/8/PPP1PPPP/RNBQKBNR w KQkq - 0 1").unwrap();
        assert_eq!(swing(&pos, "Qxd4"), 9);
        assert_eq!(suggest(&pos, 30, "Qxd4", "Mistake"), "tactic-missed");
        assert_eq!(suggest(&pos, 30, "", "Blunder"), "blunder");
        assert_eq!(suggest(&pos, 30, "", "Inaccuracy"), "calculation");
        assert_eq!(suggest(&pos, 10, "Qxd4", "Mistake"), "opening");
        assert_eq!(suggest(&position("4k3/8/8/8/3q4/8/8/3RK3 w - - 0 1").unwrap(), 40, "Rxd4", "Mistake"), "endgame");
    }
    #[test]
    fn motifs_of_the_best_line() {
        let m = |fen: &str, line: &str| motif(&position(fen).unwrap(), line);
        assert_eq!(m("r3k3/8/8/1N6/8/8/8/4K3 w - - 0 1", "Nc7+ Kd7 Nxa8"), "fork");
        assert_eq!(m("q7/8/8/k7/8/8/4K3/7R w - - 0 1", "Ra1+ Kb6 Rxa8"), "skewer");
        assert_eq!(m("4k3/8/8/8/4q3/8/3K4/7R w - - 0 1", "Re1 Qxe1+ Kxe1"), "pin");
        assert_eq!(m("4k3/8/8/3n4/8/8/8/3QK3 w - - 0 1", "Qxd5"), "hangingPiece");
        assert_eq!(m("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", "Ra8#"), "backRankMate");
        assert_eq!(m("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", "Kf1 Kf8"), "");
        assert_eq!(m("4k3/8/8/3n4/8/8/8/3QK3 w - - 0 1", ""), "");
    }
    #[test]
    fn lichess_games_and_own_reviews() {
        let entries = json!([{"eval":20},{"eval":20},{"eval":30},{"eval":40},{"eval":40},{"eval":600,"best":"g7g6","variation":"g6 Qf3 Nf6","judgment":{"name":"Blunder"}}]);
        let g = |white: &str, black: &str, variant: &str| json!({"id":"abc","variant":variant,"lastMoveAt":5,"moves":"e4 e5 Qh5 Nc6 Bc4 Nf6 Qxf7#","analysis":entries,"players":{"white":{"user":{"name":white}},"black":{"user":{"name":black}}}});
        let m = from_lichess(&g("x", "Me", "standard"), "me"); assert_eq!(m.len(), 1);
        assert_eq!((m[0].id.as_str(), m[0].color.as_str(), m[0].san.as_str(), m[0].best.as_str(), m[0].loss_cp, m[0].at), ("abc:5", "black", "Nf6", "g6", 560, 5));
        assert_eq!(m[0].fen, "r1bqkbnr/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 3 3");
        assert!(from_lichess(&g("me", "x", "standard"), "me").is_empty(), "the opponent's blunder is not ours");
        assert!(from_lichess(&g("x", "me", "chess960"), "me").is_empty());
        let mut s = Store { version: 1, stage: 1, next_id: 1, ..Store::default() };
        let mut fork = mistake("g", 10, 1, "Me", "Opp", "white", &position("r3k3/8/8/1N6/8/8/8/4K3 w - - 0 1").unwrap(), &"Kd1".parse::<SanPlus>().unwrap().san.to_move(&position("r3k3/8/8/1N6/8/8/8/4K3 w - - 0 1").unwrap()).unwrap(),
            &json!({"eval":0,"best":"b5c7","variation":"Nc7+ Kd7 Nxa8","judgment":{"name":"Mistake"}}), Some(500));
        assert_eq!((fork.motif.as_str(), fork.best.as_str(), fork.suggested.as_str()), ("fork", "Nc7+", "tactic-missed"));
        fork.at = 1; assert_eq!(s.absorb(vec![fork.clone(), m[0].clone()]), 2); assert_eq!(s.absorb(vec![fork]), 0);
        let q = s.quick_own(5, 0); assert_eq!(q.len(), 1, "only tactical mistakes become puzzles");
        assert_eq!((q[0]["answer"].as_str(), q[0]["mistake"].as_str(), q[0]["played"].as_str()), (Some("b5c7"), Some("g:10"), Some("Kd1")));
        let r = |s: &mut Store, ok, now| s.own_review("g:10", ok, now).unwrap();
        assert_eq!(r(&mut s, true, 0)["level"], 1); assert!(s.quick_own(5, DAY).is_empty() && s.quick_own(5, 3 * DAY).len() == 1);
        assert_eq!(r(&mut s, false, 0)["level"], 0); assert!(s.quick_own(5, 0).is_empty(), "a miss comes back tomorrow");
        r(&mut s, true, 0); r(&mut s, true, 0); let last = r(&mut s, true, 0);
        assert_eq!((last["level"].clone(), last["fixed"].clone()), (json!(3), json!(true)));
        assert!(s.quick_own(5, 100 * DAY).is_empty()); assert_eq!(s.motifs()[0]["fixed"], 1);
        let pos = position("4k3/8/8/1n6/8/8/R7/4K3 w - - 0 1").unwrap(); let ke2 = "Ke2".parse::<SanPlus>().unwrap().san.to_move(&pos).unwrap();
        let allowed = mistake("h", 20, 1, "Me", "Opp", "white", &pos, &ke2, &json!({"eval":-400,"best":"e1d1","variation":"Kd1","refutation":"Nc3+ Kd3 Nxa2","judgment":{"name":"Blunder"}}), Some(0));
        assert_eq!((allowed.motif.as_str(), allowed.allowed.as_str(), allowed.suggested.as_str()), ("", "fork", "blunder"));
        s.absorb(vec![allowed]); let q = s.quick_own(5, 0);
        assert_eq!((q[0]["side"].as_str(), q[0]["answer"].as_str(), q[0]["mistake"].as_str()), (Some("black"), Some("b5c3"), Some("h:20")));
        assert!(q[0]["title"].as_str().unwrap().contains("you played Ke2?, find the fork it allowed"));
        assert_eq!(q[0]["last"].as_str(), Some("e1e2"));
        let rows = s.handle(&json!({"cmd":"train_mistakes"}), &[], &[]).unwrap();
        let row = rows["mistakes"].as_array().unwrap().iter().find(|m| m["id"] == "h:20").unwrap().clone();
        assert_eq!((row["played_uci"].as_str(), row["best_uci"].as_str()), (Some("e1e2"), Some("e1d1")));
        assert_eq!(s.weak_themes(), BTreeMap::from([("fork".to_owned(), 1)]), "the fixed fork no longer counts, the allowed one does");
    }
    #[test]
    fn tags_stats_and_tests() {
        let mut s = Store { version: 1, stage: 1, next_id: 1, ..Store::default() };
        s.scan(&[game("black")]); s.scan(&[game("black")]); assert_eq!(s.mistakes.len(), 1);
        assert_eq!(s.activity.len(), 1);
        assert!(s.handle(&json!({"cmd": "train_tag_mistake", "id": "g1:5", "tag": "nope"}), &[], &[]).is_err());
        s.handle(&json!({"cmd": "train_tag_mistake", "id": "g1:5", "tag": "blunder"}), &[], &[]).unwrap();
        let st = s.handle(&json!({"cmd": "train_stats", "days": 30}), &[], &[]).unwrap();
        assert_eq!(st["stats"]["by_category"][0]["tag"], "blunder");
        let pgn = "[Event \"A\"]\n[Test \"T\"]\n[Area \"tactics\"]\n[FEN \"6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1\"]\n\n1. Ra8# *\n\n[Event \"B\"]\n[Test \"T\"]\n[Area \"endgame\"]\n[FEN \"8/8/8/8/8/2k5/8/K7 w - - 0 1\"]\n\n1. Kb1 (1. Ka2) *\n";
        s.import(&json!({"pgn": pgn})).unwrap(); assert_eq!(s.tests[0].positions.len(), 2); assert_eq!(s.tests[0].positions[1].answers.len(), 2);
        s.start("T").unwrap();
        assert!(s.answer("Ke5").is_err(), "illegal move is not recorded");
        assert_eq!(s.answer("Ra8#").unwrap()["correct"], true);
        let end = s.answer("Ka2").unwrap(); assert_eq!(end["attempt"]["correct"], 2);
        assert_eq!(s.handle(&json!({"cmd": "train_progress"}), &[], &[]).unwrap()["areas"]["tactics"]["correct"], 1);
    }
}
