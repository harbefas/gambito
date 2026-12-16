//! Course content (stages > units > lessons > steps), the concept library and lesson sessions. Format: docs/course-format.md.
//! Content: the open course embedded from `content/courses/`, plus optional packs in `<data>/content/courses/` (same format,
//! merged at load) and `$GAMBITO_CONTENT_DIR`. Progress (`course.json`): attempts/correct per concept, completions per lesson.
//! Everything is validated at load: a bad example, step or lesson is dropped and reported in `errors`, never a crash.
//!
//! XP (through the xp.rs ledger, kind "lesson"): lesson finished 10, perfect lesson (full credit on every step) +10; replaying a finished lesson gives 2.
//! Credit per scored step: first try without hints 2 (full), a hint or a retry (up to 2) 1 (half), revealed or timed out 0. Concept progress counts only full credit. A drill step also earns
//! the usual drill XP (success 12, other end 3) because the drill itself runs through the drills commands.
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Move, Position, Square, fen::Fen, san::SanPlus, uci::UciMove};
use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}};
use tokio::sync::Mutex;

const EMBEDDED: [(&str, &str, &str, &str); 1] = [("xadrez", include_str!("../content/courses/xadrez/course.json"), include_str!("../content/courses/xadrez/concepts.json"), include_str!("../content/courses/xadrez/lessons.json"))];
const MAX_SESSIONS: usize = 8;

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Example { pub fen: String, pub solution: Vec<String>, pub source: String, pub link: Option<String>, pub caption: String, pub side: String, pub goal: String, pub result: String, pub verdict: String }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Concept { pub id: String, pub name: String, pub area: String, pub stage: u8, pub theme: String, pub definition: String, pub examples: Vec<Example>, pub related: Vec<String>, pub train: String, pub study: String }
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Arrow { pub from: String, pub to: String }
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Step {
    Explain { text: String, #[serde(default)] fen: Option<String>, #[serde(default)] arrows: Vec<Arrow>, #[serde(default)] highlights: Vec<String> },
    Tap { prompt: String, fen: String, answers: Vec<String>, #[serde(default)] explanation: String, #[serde(default)] hints: Vec<String>, #[serde(default)] time_limit: Option<u32> },
    Move { prompt: String, fen: String, line: Vec<String>, #[serde(default)] explanation: String, #[serde(default)] hints: Vec<String>, #[serde(default)] alts: Vec<String>, #[serde(default)] time_limit: Option<u32> },
    Choice { prompt: String, #[serde(default)] fen: Option<String>, options: Vec<String>, answer: usize, #[serde(default)] explanation: String, #[serde(default)] time_limit: Option<u32> },
    Place { prompt: String, fen: String, piece: String, answers: Vec<String>, #[serde(default)] explanation: String, #[serde(default)] time_limit: Option<u32> },
    Drill { #[serde(default)] prompt: String, fen: String, side: String, goal: String, #[serde(default)] moves: Option<u32>, #[serde(default)] explanation: String },
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Lesson { pub id: String, pub title: String, pub concepts: Vec<String>, pub tier: String, pub checkpoint: bool, pub steps: Vec<Step> }
impl Step {
    fn time_limit(&self) -> Option<u32> { match self { Step::Tap { time_limit, .. } | Step::Move { time_limit, .. } | Step::Choice { time_limit, .. } | Step::Place { time_limit, .. } => *time_limit, _ => None } }
    fn hints(&self) -> &[String] { match self { Step::Tap { hints, .. } | Step::Move { hints, .. } => hints, _ => &[] } }
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Unit { pub id: String, pub title: String, pub lessons: Vec<String> }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Stage { pub id: String, pub title: String, pub units: Vec<Unit> }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Course { pub id: String, pub title: String, pub description: String, pub stages: Vec<Stage> }

#[derive(Clone, Serialize, Deserialize, Default)]
struct ConceptProgress { attempts: u32, correct: u32, last_at: u64 }
#[derive(Clone, Serialize, Deserialize, Default)]
struct LessonProgress { completed: u32, best: u32, last_at: u64 }
#[derive(Clone, Serialize, Deserialize, Default)]
struct Progress { version: u32, concepts: BTreeMap<String, ConceptProgress>, lessons: BTreeMap<String, LessonProgress> }

#[derive(Default)]
pub struct Library { pub courses: Vec<Course>, pub concepts: BTreeMap<String, Concept>, pub lessons: BTreeMap<String, Lesson>, pub errors: Vec<String> }

fn parse_pos(fen: &str) -> Result<Chess> { Ok(fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?) }
fn fen_of(pos: &Chess) -> String { Fen::from_position(pos, EnPassantMode::Legal).to_string() }
fn parse_move(pos: &Chess, text: &str) -> Result<Move> {
    let clean = text.trim().trim_end_matches(['!', '?']).replace("0-0", "O-O");
    if let Ok(u) = clean.parse::<UciMove>() { return u.to_move(pos).map_err(|_| anyhow::anyhow!("Illegal move: {text}")); }
    let san: SanPlus = clean.parse().map_err(|_| anyhow::anyhow!("Not a move: {text}"))?;
    san.san.to_move(pos).map_err(|_| anyhow::anyhow!("Illegal move: {text}"))
}
fn san_of(pos: &Chess, m: &Move) -> String { SanPlus::from_move(pos.clone(), m.clone()).to_string() }
fn square(s: &str) -> Result<Square> { s.parse::<Square>().map_err(|_| anyhow::anyhow!("Bad square: {s}")) }
/// Plays a SAN line from `fen`; returns the final position.
fn play_line(fen: &str, line: &[String]) -> Result<Chess> {
    let mut pos = parse_pos(fen)?;
    for s in line { let m = parse_move(&pos, s)?; pos.play_unchecked(m); }
    Ok(pos)
}
fn slug_ok(id: &str) -> bool { !id.is_empty() && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') }

fn validate_example(e: &Example) -> Result<()> {
    play_line(&e.fen, &e.solution)?;
    if !e.side.is_empty() && !["white", "black"].contains(&e.side.as_str()) { bail!("side must be white or black"); }
    Ok(())
}
fn validate_step(s: &Step) -> Result<()> {
    let squares = |a: &[String]| -> Result<()> { if a.is_empty() { bail!("no answers"); } for q in a { square(q)?; } Ok(()) };
    match s {
        Step::Explain { text, fen, arrows, highlights } => {
            if text.is_empty() { bail!("explain without text"); }
            if let Some(f) = fen { parse_pos(f)?; }
            for a in arrows { square(&a.from)?; square(&a.to)?; }
            for h in highlights { square(h)?; }
        }
        Step::Tap { fen, answers, .. } => { parse_pos(fen)?; squares(answers)?; }
        Step::Move { fen, line, alts, .. } => {
            if line.is_empty() { bail!("empty line"); }
            play_line(fen, line)?;
            for a in alts { parse_move(&parse_pos(fen)?, a)?; }
        }
        Step::Choice { fen, options, answer, .. } => { if let Some(f) = fen { parse_pos(f)?; } if options.len() < 2 || *answer >= options.len() { bail!("choice needs 2+ options and an answer index inside them"); } }
        Step::Place { fen, piece, answers, .. } => { parse_pos(fen)?; if piece.len() != 1 || !"KQRBNPkqrbnp".contains(piece.as_str()) { bail!("bad piece {piece}"); } squares(answers)?; }
        Step::Drill { fen, side, goal, moves, .. } => {
            if parse_pos(fen)?.legal_moves().is_empty() { bail!("drill position has no legal moves"); }
            if !["white", "black"].contains(&side.as_str()) { bail!("drill side must be white or black"); }
            if !["win", "draw"].contains(&goal.as_str()) { bail!("drill goal must be win or draw"); }
            if *moves == Some(0) { bail!("drill moves must be positive"); }
        }
    }
    if s.hints().iter().any(|h| h.trim().is_empty()) { bail!("empty hint"); }
    if s.time_limit() == Some(0) { bail!("time_limit must be positive"); }
    Ok(())
}

impl Library {
    /// Embedded open content, then `<data>/content` and `$GAMBITO_CONTENT_DIR` packs (same format), merged by id.
    pub fn load(data: &Path) -> Self {
        let mut lib = Library::default();
        for (id, course, concepts, lessons) in EMBEDDED { lib.add(&format!("embedded {id}"), Some(course), Some(concepts), Some(lessons)); }
        let mut dirs = vec![data.join("content")];
        if let Some(d) = std::env::var_os("GAMBITO_CONTENT_DIR") { dirs.push(PathBuf::from(d)); }
        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(dir.join("courses")) else { continue };
            let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            paths.sort();
            for p in paths {
                let read = |n: &str| std::fs::read_to_string(p.join(n)).ok();
                lib.add(&p.display().to_string(), read("course.json").as_deref(), read("concepts.json").as_deref(), read("lessons.json").as_deref());
            }
        }
        lib.finish();
        lib
    }
    fn add(&mut self, from: &str, course: Option<&str>, concepts: Option<&str>, lessons: Option<&str>) {
        fn parse<T: serde::de::DeserializeOwned>(errors: &mut Vec<String>, from: &str, what: &str, text: Option<&str>) -> Option<T> {
            serde_json::from_str(text?).map_err(|e| errors.push(format!("{from}: {what}: {e}"))).ok()
        }
        if let Some(c) = parse::<Course>(&mut self.errors, from, "course.json", course) {
            match self.courses.iter_mut().find(|x| x.id == c.id) {
                None => self.courses.push(c),
                Some(base) => {
                    if !c.title.is_empty() { base.title = c.title; }
                    if !c.description.is_empty() { base.description = c.description; }
                    for s in c.stages {
                        let Some(bs) = base.stages.iter_mut().find(|x| x.id == s.id) else { base.stages.push(s); continue };
                        if !s.title.is_empty() { bs.title = s.title; }
                        for u in s.units {
                            let Some(bu) = bs.units.iter_mut().find(|x| x.id == u.id) else { bs.units.push(u); continue };
                            if !u.title.is_empty() { bu.title = u.title; }
                            for l in u.lessons { if !bu.lessons.contains(&l) { bu.lessons.push(l); } }
                        }
                    }
                }
            }
        }
        for c in parse::<Vec<Concept>>(&mut self.errors, from, "concepts.json", concepts).unwrap_or_default() {
            match self.concepts.get_mut(&c.id) {
                None => { self.concepts.insert(c.id.clone(), c); }
                Some(b) => {
                    if !c.name.is_empty() { b.name = c.name; }
                    if !c.area.is_empty() { b.area = c.area; }
                    if c.stage > 0 { b.stage = c.stage; }
                    if !c.theme.is_empty() { b.theme = c.theme; }
                    if !c.definition.is_empty() { b.definition = c.definition; }
                    if !c.train.is_empty() { b.train = c.train; }
                    if !c.study.is_empty() { b.study = c.study; }
                    b.examples.extend(c.examples);
                    for r in c.related { if !b.related.contains(&r) { b.related.push(r); } }
                }
            }
        }
        for l in parse::<Vec<Lesson>>(&mut self.errors, from, "lessons.json", lessons).unwrap_or_default() { self.lessons.insert(l.id.clone(), l); }
    }
    /// Validation: drops what is invalid and reports it.
    fn finish(&mut self) {
        let mut errors = std::mem::take(&mut self.errors);
        self.concepts.retain(|id, c| {
            if !slug_ok(id) || c.name.is_empty() || c.definition.is_empty() || !(1..=9).contains(&c.stage) || c.area.is_empty() { errors.push(format!("concept {id}: needs a slug id, name, area, definition and stage 1-9")); return false; }
            let mut n = 0;
            c.examples.retain(|e| { n += 1; validate_example(e).map_err(|err| errors.push(format!("concept {id} example {n}: {err:#}"))).is_ok() });
            true
        });
        let ids: BTreeSet<String> = self.concepts.keys().cloned().collect();
        for c in self.concepts.values_mut() { c.related.retain(|r| { let ok = ids.contains(r) && *r != c.id; if !ok { errors.push(format!("concept {}: unknown related {r}", c.id)); } ok }); }
        self.lessons.retain(|id, l| {
            if !["", "learn", "practice", "master"].contains(&l.tier.as_str()) { errors.push(format!("lesson {id}: bad tier {}", l.tier)); return false; }
            if !slug_ok(id) || l.title.is_empty() || l.steps.is_empty() { errors.push(format!("lesson {id}: needs a slug id, title and steps")); return false; }
            if let Some(c) = l.concepts.iter().find(|c| !ids.contains(*c)) { errors.push(format!("lesson {id}: unknown concept {c}")); return false; }
            for (n, s) in l.steps.iter().enumerate() { if let Err(e) = validate_step(s) { errors.push(format!("lesson {id} step {}: {e:#}", n + 1)); return false; } }
            true
        });
        let lessons: BTreeSet<String> = self.lessons.keys().cloned().collect();
        for c in &mut self.courses { for s in &mut c.stages { for u in &mut s.units { u.lessons.retain(|l| { let ok = lessons.contains(l); if !ok { errors.push(format!("course {} unit {}: lesson {l} missing or invalid", c.id, u.id)); } ok }); } } }
        self.errors = errors;
    }
    pub fn backlinks(&self, id: &str) -> Vec<&Concept> { self.concepts.values().filter(|c| c.related.iter().any(|r| r == id)).collect() }
    fn lessons_of(&self, concept: &str) -> Vec<&Lesson> {
        let mut out = vec![];
        for c in &self.courses { for s in &c.stages { for u in &s.units { for l in &u.lessons { if let Some(l) = self.lessons.get(l) && l.concepts.iter().any(|x| x == concept) { out.push(l); } } } } }
        out
    }
}

fn fens(fen: &str, line: &[String]) -> Result<Vec<String>> {
    let mut pos = parse_pos(fen)?; let mut out = vec![fen_of(&pos)];
    for s in line { let m = parse_move(&pos, s)?; pos.play_unchecked(m); out.push(fen_of(&pos)); }
    Ok(out)
}
/// What the UI sees of a step: no answers.
fn step_view(s: &Step, index: usize, total: usize) -> Result<Value> {
    let mut v = match s {
        Step::Explain { text, fen, arrows, highlights } => json!({"type":"explain","text":text,"fen":fen,"arrows":arrows,"highlights":highlights}),
        Step::Tap { prompt, fen, answers, .. } => json!({"type":"tap","prompt":prompt,"fen":fen,"side":color_of(fen)?,"count":answers.len()}),
        Step::Move { prompt, fen, line, .. } => json!({"type":"move","prompt":prompt,"fen":fen,"side":color_of(fen)?,"plies":line.len()}),
        Step::Choice { prompt, fen, options, .. } => json!({"type":"choice","prompt":prompt,"fen":fen,"options":options}),
        Step::Place { prompt, fen, piece, .. } => json!({"type":"place","prompt":prompt,"fen":fen,"piece":piece}),
        Step::Drill { prompt, fen, side, goal, moves, .. } => json!({"type":"drill","prompt":prompt,"fen":fen,"side":side,"goal":goal,"moves":moves}),
    };
    v["index"] = json!(index); v["total"] = json!(total);
    if !s.hints().is_empty() { v["hints"] = json!(s.hints().len()); }
    if let Some(t) = s.time_limit() { v["time_limit"] = json!(t); }
    Ok(v)
}
fn color_of(fen: &str) -> Result<&'static str> { Ok(if parse_pos(fen)?.turn().is_white() { "white" } else { "black" }) }

/// A wrong answer may be retried this many times before the solution is revealed.
pub const RETRIES: u32 = 2;
/// Seconds of slack on a timed step (round trips, the board animation).
const GRACE_MS: u64 = 3000;
/// What the judging of one answer found.
enum Verdict { Free, Right, Wrong, Going }
/// The reply that reveals a step's solution (shown after the last retry, a timeout, or a drill).
fn reveal(step: &Step, ply: usize) -> Result<Value> {
    Ok(match step {
        Step::Tap { answers, explanation, .. } | Step::Place { answers, explanation, .. } => json!({"correct":false,"explanation":explanation,"expected":answers}),
        Step::Choice { options, answer, explanation, .. } => json!({"correct":false,"explanation":explanation,"expected":options[*answer]}),
        Step::Move { fen, line, explanation, .. } => {
            let pos = play_line(fen, &line[..ply])?;
            let mut shown = pos.clone(); shown.play_unchecked(parse_move(&pos, &line[ply])?);
            json!({"correct":false,"explanation":explanation,"expected":line[ply],"fen":fen_of(&shown)})
        }
        Step::Drill { explanation, .. } => json!({"correct":false,"explanation":explanation}),
        Step::Explain { .. } => json!({}),
    })
}

pub struct Session { id: String, lesson: String, concepts: Vec<String>, idx: usize, ply: usize, correct: u32, scored: u32, misses: u32, wrong: u32, hints_used: usize, started: Option<u64>, points: u32 }
impl Session {
    pub fn new(id: String, lesson: &Lesson) -> Self { Self { id, lesson: lesson.id.clone(), concepts: lesson.concepts.clone(), idx: 0, ply: 0, correct: 0, scored: 0, misses: 0, wrong: 0, hints_used: 0, started: None, points: 0 } }
    pub fn finished(&self, lesson: &Lesson) -> bool { self.idx >= lesson.steps.len() }
    /// Credit of the lesson in percent (a step is worth 2 points: first try without hints; 1: hints or a retry; 0: revealed).
    fn percent(&self) -> u32 { if self.scored == 0 { 100 } else { 100 * self.points / (2 * self.scored) } }
    /// Judges one answer to the current step. Returns the reply and, when a scored step ended, its credit (2 full, 1 with hints or retries, 0 missed).
    /// Special answers: `{hint:true}` reveals the next hint, `{ready:true}` starts the clock of a timed step, `{timeout:true}` gives a timed step up.
    pub fn answer(&mut self, lesson: &Lesson, a: &Value, now: u64) -> Result<(Value, Option<u32>)> {
        let step = lesson.steps.get(self.idx).context("The lesson has no more steps")?;
        let text = |k: &str| a[k].as_str().unwrap_or("");
        if a["ready"] == true { self.started = Some(now); return Ok((json!({"ready":true,"step_done":false}), None)); }
        if a["hint"] == true {
            let hints = step.hints();
            if self.ply > 0 || self.hints_used >= hints.len() { bail!("No more hints"); }
            self.hints_used += 1;
            return Ok((json!({"hint":hints[self.hints_used - 1],"hints_used":self.hints_used,"hints_left":hints.len() - self.hints_used,"step_done":false}), None));
        }
        let limit_ms = step.time_limit().map(|t| t as u64 * 1000);
        let timeout = a["timeout"] == true;
        if timeout && !limit_ms.zip(self.started).is_some_and(|(l, s)| now + 1500 >= s + l) { bail!("Time is not up"); }
        let late = limit_ms.zip(self.started).is_some_and(|(l, s)| now > s + l + GRACE_MS);
        let (mut reply, verdict): (Value, Verdict) = if timeout || late {
            let mut r = reveal(step, self.ply)?; r["timeout"] = json!(true); (r, Verdict::Wrong)
        } else { match step {
            Step::Explain { .. } => (json!({}), Verdict::Free),
            Step::Tap { answers, explanation, .. } | Step::Place { answers, explanation, .. } => {
                let sq = square(text("square"))?.to_string();
                let ok = answers.iter().any(|x| *x == sq);
                (json!({"correct":ok,"explanation":explanation,"expected":answers}), if ok { Verdict::Right } else { Verdict::Wrong })
            }
            Step::Choice { options, answer, explanation, .. } => {
                let pick = a["choice"].as_u64().context("Choose an option")? as usize;
                if pick >= options.len() { bail!("No such option"); }
                (json!({"correct":pick == *answer,"explanation":explanation,"expected":options[*answer]}), if pick == *answer { Verdict::Right } else { Verdict::Wrong })
            }
            Step::Drill { explanation, .. } => {
                let outcome = a["drill_outcome"].as_str().context("Finish the drill first")?;
                (json!({"correct":outcome == "success","explanation":explanation,"outcome":outcome}), if outcome == "success" { Verdict::Right } else { Verdict::Wrong })
            }
            Step::Move { fen, line, explanation, alts, .. } => {
                let pos = play_line(fen, &line[..self.ply])?;
                let mv = parse_move(&pos, text("move"))?;
                let want = parse_move(&pos, &line[self.ply])?;
                let san = san_of(&pos, &mv);
                let mut after = pos.clone(); after.play_unchecked(mv.clone());
                // Any move that mates is as good as the stored one; `alts` are other first moves that are equally correct.
                let alt = self.ply == 0 && alts.iter().any(|x| parse_move(&pos, x).is_ok_and(|m| m == mv));
                if mv != want && !after.is_checkmate() && !alt {
                    let mut shown = pos.clone(); shown.play_unchecked(want);
                    (json!({"correct":false,"san":san,"after_fen":fen_of(&after),"good_fen":fen_of(&shown),"mover":color_of(&fen_of(&pos))?}), Verdict::Wrong)
                } else {
                    self.ply += 1;
                    let mut r = json!({"correct":true,"san":san,"fen":fen_of(&after)});
                    if after.is_checkmate() || (alt && mv != want) { self.ply = line.len(); }
                    else if self.ply < line.len() {
                        let reply = parse_move(&after, &line[self.ply])?;
                        let mut shown = after.clone(); shown.play_unchecked(reply);
                        self.ply += 1;
                        r["reply"] = json!({"san":line[self.ply - 1],"fen":fen_of(&shown)});
                    }
                    if self.ply >= line.len() { r["explanation"] = json!(explanation); (r, Verdict::Right) } else { (r, Verdict::Going) }
                }
            }
        } };
        let retryable = !timeout && !late && !matches!(step, Step::Drill { .. });
        if matches!(verdict, Verdict::Wrong) && retryable && self.wrong < RETRIES {
            self.wrong += 1;
            reply["retry"] = json!(true); reply["retries_left"] = json!(RETRIES - self.wrong); reply["step_done"] = json!(false);
            if let Some(o) = reply.as_object_mut() { o.remove("expected"); o.remove("explanation"); if !o.contains_key("after_fen") { o.remove("fen"); } }
            return Ok((reply, None));
        }
        let credit = match verdict {
            Verdict::Free | Verdict::Going => None,
            Verdict::Right => Some(if self.wrong == 0 && self.hints_used == 0 { 2 } else { 1 }),
            Verdict::Wrong => Some(0),
        };
        if matches!(verdict, Verdict::Wrong) && !(timeout || late) {
            // Final miss: show the solution (the wrong-move details stay for the daemon's refutation).
            let mut shown = reveal(step, self.ply)?;
            if let (Some(r), Some(s)) = (reply.as_object_mut(), shown.as_object_mut()) { for (k, v) in s.iter() { r.insert(k.clone(), v.clone()); } }
            if matches!(step, Step::Drill { .. }) { reply["correct"] = json!(false); }
        }
        let done = !matches!(verdict, Verdict::Going);
        reply["step_done"] = json!(done);
        if done {
            self.idx += 1; self.ply = 0; self.wrong = 0; self.hints_used = 0; self.started = None;
            if let Some(c) = credit { self.scored += 1; self.points += c; if c == 2 { self.correct += 1; } else { self.misses += 1; } }
            reply["finished"] = json!(self.finished(lesson));
            reply["next"] = match lesson.steps.get(self.idx) { Some(s) => step_view(s, self.idx, lesson.steps.len())?, None => Value::Null };
        }
        Ok((reply, credit))
    }
}

/// One-sentence explanation of a wrong move from two engine evaluations (white's point of view): the position after the move played,
/// and after the move the lesson wanted. Portuguese, like the rest of the content; SAN stays English.
pub fn refutation(played: &str, mover_white: bool, after_played: &Value, after_good: &Value) -> Option<String> {
    let cp = |e: &Value| crate::study::eval_cp(e).map(|c| if mover_white { c } else { -c });
    let fmt = |c: i64| if c.abs() >= 9000 { if c > 0 { "mate a seu favor".to_string() } else { "mate contra você".to_string() } } else { format!("{:+.1}", c as f64 / 100.0) };
    let (bad, good) = (cp(after_played)?, cp(after_good)?);
    let pv: Vec<&str> = after_played["pv"].as_array()?.iter().filter_map(|m| m.as_str()).collect();
    let dots = if mover_white { "…" } else { "" };
    let line = match pv.as_slice() {
        [] => String::new(),
        [one] => format!(" A melhor resposta é {dots}{one}."),
        [first, rest @ ..] => format!(" A melhor resposta é {dots}{first} (linha: {dots}{first} {}).", rest.iter().take(3).copied().collect::<Vec<_>>().join(" ")),
    };
    Some(format!("Depois de {played}?{line} Avaliação para você: {} em vez de {}.", fmt(bad), fmt(good)))
}

pub struct Courses { lib: Library, path: PathBuf, progress: Mutex<Progress>, sessions: Mutex<Vec<Session>>, serial: Mutex<u64> }
impl Courses {
    pub fn load(data: &Path) -> Result<Self> {
        let path = data.join("course.json");
        let progress = if path.exists() { serde_json::from_slice(&std::fs::read(&path)?).context("Invalid course progress file; kept for recovery")? } else { Progress { version: 1, ..Default::default() } };
        Ok(Self { lib: Library::load(data), path, progress: Mutex::new(progress), sessions: Mutex::new(vec![]), serial: Mutex::new(0) })
    }
    fn save(&self, p: &Progress) -> Result<()> {
        crate::private_dir(self.path.parent().context("Missing data folder")?)?;
        let tmp = self.path.with_extension("tmp"); std::fs::write(&tmp, serde_json::to_vec(p)?)?; std::fs::rename(tmp, &self.path)?; Ok(())
    }
    fn concept_summary(&self, c: &Concept, p: &Progress) -> Value {
        let pr = p.concepts.get(&c.id).cloned().unwrap_or_default();
        json!({"id":c.id,"name":c.name,"area":c.area,"stage":c.stage,"theme":c.theme,"examples":c.examples.len(),"lessons":self.lib.lessons_of(&c.id).len(),"attempts":pr.attempts,"correct":pr.correct})
    }
    fn course_view(&self, c: &Course, p: &Progress) -> Value {
        let lesson = |id: &String| { let l = &self.lib.lessons[id]; let pr = p.lessons.get(id).cloned().unwrap_or_default(); json!({"id":l.id,"title":l.title,"concepts":l.concepts,"tier":l.tier,"checkpoint":l.checkpoint,"steps":l.steps.len(),"completed":pr.completed,"best":pr.best}) };
        let stages: Vec<Value> = c.stages.iter().map(|s| json!({"id":s.id,"title":s.title,"units":s.units.iter().map(|u| json!({"id":u.id,"title":u.title,"lessons":u.lessons.iter().map(lesson).collect::<Vec<_>>()})).collect::<Vec<_>>()})).collect();
        json!({"id":c.id,"title":c.title,"description":c.description,"stages":stages})
    }
    pub async fn handle(&self, req: &Value) -> Result<Value> {
        let text = |k: &str| req[k].as_str().unwrap_or("");
        let now = crate::game::now_ms();
        match text("cmd") {
            "course_list" => {
                let p = self.progress.lock().await;
                let courses: Vec<Value> = self.lib.courses.iter().map(|c| {
                    let ids: Vec<&String> = c.stages.iter().flat_map(|s| &s.units).flat_map(|u| &u.lessons).collect();
                    json!({"id":c.id,"title":c.title,"description":c.description,"lessons":ids.len(),"completed":ids.iter().filter(|i| p.lessons.get(**i).is_some_and(|l| l.completed > 0)).count()})
                }).collect();
                Ok(json!({"courses":courses,"concepts":self.lib.concepts.len(),"errors":self.lib.errors}))
            }
            "course_get" => {
                let p = self.progress.lock().await;
                let c = self.lib.courses.iter().find(|c| c.id == text("course")).context("Course not found")?;
                Ok(json!({"course":self.course_view(c, &p),"errors":self.lib.errors}))
            }
            "concept_list" => {
                let p = self.progress.lock().await;
                let (area, stage, q) = (text("area"), req["stage"].as_u64().unwrap_or(0), text("search").trim().to_lowercase());
                let mut list: Vec<&Concept> = self.lib.concepts.values().filter(|c| (area.is_empty() || c.area == area) && (stage == 0 || c.stage as u64 == stage)
                    && (q.is_empty() || c.name.to_lowercase().contains(&q) || c.id.contains(&q) || c.definition.to_lowercase().contains(&q))).collect();
                list.sort_by(|a, b| (a.stage, &a.area, &a.name).cmp(&(b.stage, &b.area, &b.name)));
                let areas: BTreeSet<&String> = self.lib.concepts.values().map(|c| &c.area).collect();
                let stages: BTreeSet<u8> = self.lib.concepts.values().map(|c| c.stage).collect();
                Ok(json!({"concepts":list.iter().map(|c| self.concept_summary(c, &p)).collect::<Vec<_>>(),"total":self.lib.concepts.len(),"areas":areas,"stages":stages}))
            }
            "concept_get" => {
                let p = self.progress.lock().await;
                let c = self.lib.concepts.get(text("concept")).context("Concept not found")?;
                let name = |id: &String| json!({"id":id,"name":self.lib.concepts.get(id).map(|c| c.name.clone()).unwrap_or_default()});
                let pr = p.concepts.get(&c.id).cloned().unwrap_or_default();
                // Each example also carries the FEN before the first move and after every ply, for the live board.
                let mut concept = serde_json::to_value(c)?;
                for (e, v) in c.examples.iter().zip(concept["examples"].as_array_mut().into_iter().flatten()) { v["fens"] = json!(fens(&e.fen, &e.solution)?); }
                Ok(json!({"concept":concept,"related":c.related.iter().map(name).collect::<Vec<_>>(),"backlinks":self.lib.backlinks(&c.id).iter().map(|b| json!({"id":b.id,"name":b.name})).collect::<Vec<_>>(),
                    "lessons":self.lib.lessons_of(&c.id).iter().map(|l| json!({"id":l.id,"title":l.title,"completed":p.lessons.get(&l.id).map_or(0, |x| x.completed)})).collect::<Vec<_>>(),
                    "progress":{"attempts":pr.attempts,"correct":pr.correct}}))
            }
            "lesson_start" => {
                let lesson = if !text("lesson").is_empty() { self.lib.lessons.get(text("lesson")) } else { self.lib.lessons_of(text("concept")).first().copied() }.context("Lesson not found")?;
                let id = { let mut n = self.serial.lock().await; *n += 1; format!("lesson-session-{}-{}", now, *n) };
                let s = Session::new(id.clone(), lesson);
                let mut q = self.sessions.lock().await;
                q.push(s); if q.len() > MAX_SESSIONS { q.remove(0); }
                Ok(json!({"session":id,"lesson":{"id":lesson.id,"title":lesson.title,"concepts":if lesson.checkpoint { vec![] } else { lesson.concepts.clone() },"tier":lesson.tier,"checkpoint":lesson.checkpoint},"step":step_view(&lesson.steps[0], 0, lesson.steps.len())?,"total":lesson.steps.len()}))
            }
            "lesson_answer" => {
                let mut q = self.sessions.lock().await;
                let s = q.iter_mut().find(|s| s.id == text("session")).context("Lesson session not found")?;
                let lesson = self.lib.lessons.get(&s.lesson).context("Lesson not found")?;
                let (reply, scored) = s.answer(lesson, &req["answer"].is_object().then(|| req["answer"].clone()).unwrap_or(req.clone()), now)?;
                if let Some(credit) = scored {
                    let mut p = self.progress.lock().await;
                    for c in &s.concepts { let e = p.concepts.entry(c.clone()).or_default(); e.attempts += 1; e.correct += (credit == 2) as u32; e.last_at = now; }
                    self.save(&p)?;
                }
                Ok(reply)
            }
            "lesson_finish" => {
                let mut q = self.sessions.lock().await;
                let at = q.iter().position(|s| s.id == text("session")).context("Lesson session not found")?;
                let lesson = self.lib.lessons.get(&q[at].lesson).context("Lesson not found")?;
                if !q[at].finished(lesson) { bail!("The lesson is not finished"); }
                let s = q.remove(at);
                let pct = s.percent();
                let mut p = self.progress.lock().await;
                let e = p.lessons.entry(lesson.id.clone()).or_default(); let replay = e.completed > 0; e.completed += 1; e.best = e.best.max(pct); e.last_at = now;
                self.save(&p)?;
                let concepts: Vec<Value> = lesson.concepts.iter().map(|c| { let pr = p.concepts.get(c).cloned().unwrap_or_default(); json!({"id":c,"name":self.lib.concepts.get(c).map(|x| x.name.clone()),"attempts":pr.attempts,"correct":pr.correct}) }).collect();
                Ok(json!({"lesson":lesson.id,"correct":s.correct,"total":s.scored,"misses":s.misses,"perfect":s.misses == 0 && s.scored > 0,"replay":replay,"percent":pct,"concepts":concepts}))
            }
            _ => bail!("Unknown course command"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FORK: &str = "2r4k/6RP/8/3p4/pp1qn3/3N1Q2/PPP5/1K5R b - - 0 35";
    fn lesson() -> Lesson {
        serde_json::from_value(json!({"id":"garfo","title":"Garfo","concepts":["garfo"],"steps":[
            {"type":"explain","text":"intro","fen":FORK,"arrows":[{"from":"e4","to":"d2"}],"highlights":["d2"]},
            {"type":"move","prompt":"p","fen":FORK,"line":["Nd2+","Ka1","Nxf3"],"explanation":"fork"},
            {"type":"tap","prompt":"t","fen":FORK,"answers":["d2"]},
            {"type":"choice","prompt":"c","options":["a","b","c"],"answer":1},
            {"type":"place","prompt":"pl","fen":FORK,"piece":"n","answers":["d2","f3"]},
            {"type":"drill","fen":"8/8/8/4k3/8/8/8/K6Q w - - 0 1","side":"white","goal":"win"}]})).unwrap()
    }
    fn lib_with(concepts: Value, lessons: Value) -> Library {
        let mut l = Library::default(); l.add("test", None, Some(&concepts.to_string()), Some(&lessons.to_string())); l.finish(); l
    }
    #[test]
    fn embedded_content_loads_without_errors() {
        let l = Library::load(Path::new("/nonexistent"));
        assert!(l.errors.is_empty(), "{:?}", l.errors);
        assert!(l.concepts.len() >= 61 && !l.lessons.is_empty() && !l.courses.is_empty());
    }
    #[test]
    fn validation_reports_instead_of_crashing() {
        let c = |extra: Value| { let mut v = json!({"id":"x","name":"X","area":"tactic","stage":1,"definition":"d"}); v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone()); v };
        let l = lib_with(json!([c(json!({"examples":[{"fen":"not a fen","solution":[]},{"fen":FORK,"solution":["Nd2+","Kb2"]},{"fen":FORK,"solution":["Nd2+","Ka1"]}]})), c(json!({"id":"y","related":["nope"]})), {"id":"Bad Id"}]),
            json!([{"id":"l1","title":"t","concepts":["x"],"steps":[{"type":"move","prompt":"p","fen":FORK,"line":["Qh8"]}]},
                   {"id":"l2","title":"t","concepts":["x"],"steps":[{"type":"choice","prompt":"p","options":["a","b"],"answer":2}]},
                   {"id":"l3","title":"t","concepts":["ghost"],"steps":[{"type":"explain","text":"hi"}]},
                   {"id":"l4","title":"t","concepts":["x"],"steps":[{"type":"tap","prompt":"p","fen":FORK,"answers":["z9"]}]},
                   {"id":"l5","title":"t","concepts":["x"],"steps":[{"type":"drill","fen":FORK,"side":"green","goal":"win"}]},
                   {"id":"ok","title":"t","concepts":["x"],"steps":[{"type":"explain","text":"hi"}]}]));
        assert_eq!(l.concepts["x"].examples.len(), 1, "only the legal example survives");
        assert!(l.concepts["y"].related.is_empty() && !l.concepts.contains_key("Bad Id"));
        assert_eq!(l.lessons.keys().collect::<Vec<_>>(), vec!["ok"]);
        assert_eq!(l.errors.len(), 9, "{:#?}", l.errors);
    }
    #[test]
    fn packs_merge_by_id() {
        let mut l = Library::default();
        l.add("open", None, Some(&json!([{"id":"a","name":"A","area":"tactic","stage":1,"definition":"d","examples":[]}]).to_string()), None);
        l.add("pack", None, Some(&json!([{"id":"a","examples":[{"fen":FORK,"solution":["Nd2+"]}]}]).to_string()), None);
        l.finish();
        assert_eq!(l.concepts["a"].examples.len(), 1); assert_eq!(l.concepts["a"].name, "A");
    }
    #[test]
    fn backlinks_are_computed() {
        let l = lib_with(json!([{"id":"a","name":"A","area":"endgame","stage":1,"definition":"d","related":["b"]},{"id":"b","name":"B","area":"endgame","stage":1,"definition":"d"}]), json!([]));
        assert_eq!(l.backlinks("b").iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["a"]); assert!(l.backlinks("a").is_empty());
    }
    #[test]
    fn full_lesson_flow() {
        let l = lesson(); let mut s = Session::new("s".into(), &l);
        let (r, sc) = s.answer(&l, &json!({}), 0).unwrap(); assert_eq!((sc, r["next"]["type"].as_str()), (None, Some("move")));
        // right move plays the opponent's reply automatically; the step ends on the last solver move
        let (r, sc) = s.answer(&l, &json!({"move":"Nd2+"}), 0).unwrap(); assert_eq!((sc, r["step_done"].as_bool(), r["reply"]["san"].as_str()), (None, Some(false), Some("Ka1")));
        let (r, sc) = s.answer(&l, &json!({"move":"d2f3"}), 0).unwrap(); assert_eq!((sc, r["step_done"].as_bool(), r["next"]["type"].as_str()), (Some(2), Some(true), Some("tap")));
        let (r, sc) = s.answer(&l, &json!({"square":"d2"}), 0).unwrap(); assert_eq!((sc, r["correct"].as_bool()), (Some(2), Some(true)));
        // a choice missed three times (2 retries) is revealed
        for left in [1, 0] { let (r, sc) = s.answer(&l, &json!({"choice":0}), 0).unwrap(); assert_eq!((sc, r["retry"].as_bool(), r["retries_left"].as_u64(), r.get("expected")), (None, Some(true), Some(left), None)); }
        let (r, sc) = s.answer(&l, &json!({"choice":0}), 0).unwrap(); assert_eq!((sc, r["expected"].as_str(), r["step_done"].as_bool()), (Some(0), Some("b"), Some(true)));
        let (_, sc) = s.answer(&l, &json!({"square":"f3"}), 0).unwrap(); assert_eq!(sc, Some(2));
        assert!(s.answer(&l, &json!({}), 0).is_err(), "drill needs its outcome");
        let (r, sc) = s.answer(&l, &json!({"drill_outcome":"success"}), 0).unwrap(); assert_eq!((sc, r["finished"].as_bool(), r["next"].is_null()), (Some(2), Some(true), true));
        assert_eq!((s.correct, s.scored, s.misses, s.points, s.percent()), (4, 5, 1, 8, 80));
        assert!(s.answer(&l, &json!({}), 0).is_err());
    }
    fn at(l: &Lesson, i: usize) -> Session { let mut s = Session::new("s".into(), l); s.idx = i; s }
    #[test]
    fn answers_are_checked_per_step_type() {
        let l = lesson();
        assert_eq!(at(&l, 2).answer(&l, &json!({"square":"a1"}), 0).unwrap().1, None, "a wrong tap is retried");
        assert!(at(&l, 2).answer(&l, &json!({"square":"zz"}), 0).is_err());
        assert!(at(&l, 3).answer(&l, &json!({"choice":9}), 0).is_err());
        assert_eq!(at(&l, 4).answer(&l, &json!({"square":"d2"}), 0).unwrap().1, Some(2));
        assert_eq!(at(&l, 5).answer(&l, &json!({"drill_outcome":"fail"}), 0).unwrap().1, Some(0), "drills are not retried");
        assert!(at(&l, 1).answer(&l, &json!({"move":"Qxq9"}), 0).is_err());
        // a mating alternative to the stored move is accepted
        let mate: Lesson = serde_json::from_value(json!({"id":"m","title":"m","steps":[{"type":"move","prompt":"p","fen":"k7/8/1K6/8/8/8/8/6RR w - - 0 1","line":["Rg8#"]}]})).unwrap();
        assert_eq!(at(&mate, 0).answer(&mate, &json!({"move":"Rh8#"}), 0).unwrap().1, Some(2));
        assert_eq!(at(&mate, 0).answer(&mate, &json!({"move":"Rd1"}), 0).unwrap().1, None);
    }
    #[test]
    fn retries_then_reveal_with_details_for_the_refutation() {
        let l = lesson(); let mut s = at(&l, 1);
        let (r, sc) = s.answer(&l, &json!({"move":"Nf2"}), 0).unwrap();
        assert_eq!((sc, r["retry"].as_bool(), r["retries_left"].as_u64(), r["san"].as_str(), r["mover"].as_str()), (None, Some(true), Some(1), Some("Nf2"), Some("black")));
        assert!(r["after_fen"].is_string() && r.get("expected").is_none(), "the answer stays hidden while retrying");
        s.answer(&l, &json!({"move":"Nf2"}), 0).unwrap();
        let (r, sc) = s.answer(&l, &json!({"move":"Nf2"}), 0).unwrap();
        assert_eq!((sc, r["expected"].as_str(), r["step_done"].as_bool(), s.misses), (Some(0), Some("Nd2+"), Some(true), 1));
        assert!(r["good_fen"].is_string() && r["fen"].is_string());
        // first miss, then right: half credit
        let mut s = at(&l, 1);
        s.answer(&l, &json!({"move":"Nf2"}), 0).unwrap(); s.answer(&l, &json!({"move":"Nd2+"}), 0).unwrap();
        assert_eq!(s.answer(&l, &json!({"move":"Nxf3"}), 0).unwrap().1, Some(1));
        assert_eq!((s.correct, s.misses, s.percent()), (0, 1, 50));
    }
    #[test]
    fn hints_cost_credit_and_run_out() {
        let l: Lesson = serde_json::from_value(json!({"id":"h","title":"h","steps":[
            {"type":"move","prompt":"p","fen":FORK,"line":["Nd2+","Ka1","Nxf3"],"hints":["tema","peça","casa"]},
            {"type":"tap","prompt":"t","fen":FORK,"answers":["d2"],"hints":["dica"]},
            {"type":"choice","prompt":"c","options":["a","b"],"answer":0}]})).unwrap();
        assert_eq!(step_view(&l.steps[0], 0, 3).unwrap()["hints"], 3);
        let mut s = at(&l, 0);
        let (r, sc) = s.answer(&l, &json!({"hint":true}), 0).unwrap(); assert_eq!((sc, r["hint"].as_str(), r["hints_left"].as_u64(), r["step_done"].as_bool()), (None, Some("tema"), Some(2), Some(false)));
        s.answer(&l, &json!({"hint":true}), 0).unwrap(); s.answer(&l, &json!({"hint":true}), 0).unwrap();
        assert!(s.answer(&l, &json!({"hint":true}), 0).is_err(), "out of hints");
        s.answer(&l, &json!({"move":"Nd2+"}), 0).unwrap();
        assert!(s.answer(&l, &json!({"hint":true}), 0).is_err(), "hints belong to the first move");
        assert_eq!(s.answer(&l, &json!({"move":"Nxf3"}), 0).unwrap().1, Some(1));
        s.answer(&l, &json!({"hint":true}), 0).unwrap();
        assert_eq!(s.answer(&l, &json!({"square":"d2"}), 0).unwrap().1, Some(1));
        assert!(s.answer(&l, &json!({"hint":true}), 0).is_err(), "choice steps have no hints");
    }
    #[test]
    fn alts_are_accepted_as_first_move() {
        let l: Lesson = serde_json::from_value(json!({"id":"a","title":"a","steps":[{"type":"move","prompt":"p","fen":FORK,"line":["Nd2+","Ka1","Nxf3"],"alts":["Nc3+"]}]})).unwrap();
        assert!(validate_step(&l.steps[0]).is_ok());
        let (r, sc) = at(&l, 0).answer(&l, &json!({"move":"Nc3+"}), 0).unwrap();
        assert_eq!((sc, r["step_done"].as_bool(), r["finished"].as_bool()), (Some(2), Some(true), Some(true)));
        let bad: Step = serde_json::from_value(json!({"type":"move","prompt":"p","fen":FORK,"line":["Nd2+"],"alts":["Qxx9"]})).unwrap();
        assert!(validate_step(&bad).is_err());
    }
    #[test]
    fn time_limits() {
        let l: Lesson = serde_json::from_value(json!({"id":"t","title":"t","tier":"master","steps":[
            {"type":"tap","prompt":"t","fen":FORK,"answers":["d2"],"time_limit":10},
            {"type":"tap","prompt":"t","fen":FORK,"answers":["d2"],"time_limit":10},
            {"type":"choice","prompt":"c","options":["a","b"],"answer":0,"time_limit":10}]})).unwrap();
        // in time
        let mut s = at(&l, 0); s.answer(&l, &json!({"ready":true}), 1000).unwrap();
        assert_eq!(s.answer(&l, &json!({"square":"d2"}), 9000).unwrap().1, Some(2));
        // too late: counts as a miss and reveals, no retry
        let mut s = at(&l, 0); s.answer(&l, &json!({"ready":true}), 1000).unwrap();
        let (r, sc) = s.answer(&l, &json!({"square":"d2"}), 20000).unwrap(); assert_eq!((sc, r["timeout"].as_bool(), r["expected"][0].as_str()), (Some(0), Some(true), Some("d2")));
        // the client gives up when its clock runs out; an early claim is refused
        let mut s = at(&l, 1); s.answer(&l, &json!({"ready":true}), 0).unwrap();
        assert!(s.answer(&l, &json!({"timeout":true}), 5000).is_err());
        assert_eq!(s.answer(&l, &json!({"timeout":true}), 9000).unwrap().1, Some(0));
        // untimed steps ignore the clock and refuse a timeout
        assert!(at(&lesson(), 2).answer(&lesson(), &json!({"timeout":true}), 99999).is_err());
        assert_eq!(l.tier, "master");
    }
    #[test]
    fn refutation_sentence() {
        let bad = json!({"cp":-320,"pv":["Qa5+","Bd2","Qxe5"]}); let good = json!({"cp":40,"pv":[]});
        let t = refutation("Nxe5", true, &bad, &good).unwrap();
        assert!(t.starts_with("Depois de Nxe5?") && t.contains("…Qa5+ (linha: …Qa5+ Bd2 Qxe5)") && t.contains("-3.2 em vez de +0.4"), "{t}");
        let t = refutation("Qa5", false, &json!({"cp":300,"pv":["Nxe5"]}), &json!({"cp":-40,"pv":[]})).unwrap();
        assert!(t.contains("resposta é Nxe5.") && t.contains("-3.0 em vez de +0.4"), "{t}");
        assert!(refutation("a", true, &json!({"cp":null,"mate":null}), &good).is_none());
    }
    #[test]
    fn tier_is_validated() {
        let l = lib_with(json!([{"id":"x","name":"X","area":"tactic","stage":1,"definition":"d"}]), json!([
            {"id":"a","title":"t","concepts":["x"],"tier":"practice","steps":[{"type":"explain","text":"hi"}]},
            {"id":"b","title":"t","concepts":["x"],"tier":"expert","steps":[{"type":"explain","text":"hi"}]}]));
        assert_eq!(l.lessons.keys().collect::<Vec<_>>(), vec!["a"]);
    }
}
