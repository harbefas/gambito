//! Training assessment: mistake taxonomy for your own games, monthly stats, position tests and stage progress.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use shakmaty::{CastlingMode, Chess, Color, Position, Role, fen::Fen, san::SanPlus, uci::UciMove};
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
struct Mistake { id: String, game: String, ply: usize, at: u64, white: String, black: String, color: String, fen: String, san: String, best: String, line: String, judgment: String, loss_cp: i64, phase: String, suggested: String, tag: String }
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
/// The user's inaccuracies, mistakes and blunders from a finished game with Lichess analysis.
fn extract(game: &Game) -> Vec<Mistake> {
    let (Some(color), Some(analysis)) = (game.color.as_deref(), &game.lichess_analysis) else { return vec![] };
    let (Some(entries), Ok(fens)) = (analysis["moves"].as_array(), game.fens()) else { return vec![] };
    let cp = |e: &Value| e["mate"].as_i64().map(|m| m.signum() * (10_000 - m.abs().min(100))).or(e["eval"].as_i64().or(e["cp"].as_i64()));
    let mut out = vec![];
    for (ply, entry) in entries.iter().enumerate().take(game.moves.len()) {
        let white = ply % 2 == 0;
        if entry["judgment"].is_null() || white != (color == "white") { continue; }
        let (Ok(pos), Some(uci)) = (position(&fens[ply]), game.moves.get(ply)) else { continue };
        let Some(san) = uci.parse::<UciMove>().ok().and_then(|u| u.to_move(&pos).ok()).map(|m| SanPlus::from_move(pos.clone(), m).to_string()) else { continue };
        let best = entry["best"].as_str().and_then(|b| b.parse::<UciMove>().ok()).and_then(|u| u.to_move(&pos).ok()).map(|m| SanPlus::from_move(pos.clone(), m).to_string()).unwrap_or_default();
        let line = entry["variation"].as_str().map(str::to_owned).unwrap_or_else(|| best.clone());
        let before = if ply == 0 { Some(20) } else { cp(&entries[ply - 1]) };
        let loss = match (before, cp(entry)) { (Some(b), Some(a)) => (if white { b - a } else { a - b }).clamp(0, 1000), _ => 0 };
        let judgment = entry["judgment"]["name"].as_str().unwrap_or("Mistake").to_owned();
        out.push(Mistake { id: format!("{}:{ply}", game.id), game: game.id.clone(), ply, at: game.updated_ms, white: game.white.clone(), black: game.black.clone(), color: color.into(), fen: fens[ply].clone(), san, suggested: suggest(&pos, ply, &line, &judgment).into(), phase: phase(&pos, ply).into(), best, line, judgment, loss_cp: loss, tag: String::new() });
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
        let s: Self = serde_json::from_slice(&std::fs::read(path)?).context("Invalid training file; kept for recovery")?;
        ensure!(s.version == 1, "Unsupported training version"); Ok(s)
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
                Ok(json!({"mistakes": list, "categories": CATEGORIES}))
            }
            "train_tag_mistake" => {
                let tag = req["tag"].as_str().unwrap_or(""); ensure!(tag.is_empty() || CATEGORIES.contains(&tag), "Category must be one of {}", CATEGORIES.join(", "));
                let id = req["id"].as_str().context("Choose a mistake")?; let m = self.mistakes.iter_mut().find(|m| m.id == id).context("Mistake not found")?;
                m.tag = tag.into(); Ok(json!({"mistake": m}))
            }
            "train_stats" => { self.scan(games); Ok(json!({"stats": self.stats(days)})) }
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
