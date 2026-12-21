//! Reference screens of the course (docs/course-format.md, "Reference content"): stage screens with the exit exam (items ticked from the training,
//! drills and Lichess rating data when computable, manual checkboxes otherwise), "How this course works", the timeline of champions and schools,
//! personal-pack books (reader with bookmarks), personal notes (`notes.json`) and the global search.
//! Content: `reference.json` of the open course, merged with `<data>/content/courses/<id>/reference.json` packs; books live in `<data>/content/books/<id>/`.
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::{Path, PathBuf}};
use tokio::sync::Mutex;
use crate::course::{Concept, Course, Lesson};

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Auto { pub kind: String, pub areas: Vec<String>, pub min: u32, pub perf: String, pub days: u32, #[serde(rename = "match")] pub terms: Vec<String> }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ExamItem { pub id: String, pub text: String, pub auto: Option<Auto> }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BookRef { pub title: String, pub author: String, pub notes: String, pub calibre: String }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct StageRef { pub id: String, pub rating: String, pub focus: String, pub goals: Vec<String>, pub concepts: Vec<String>, pub topics: Vec<String>, pub books: Vec<BookRef>, pub exam: Vec<ExamItem> }
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Section { pub title: String, pub text: String }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Champion { pub name: String, pub years: String }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TlGame { pub id: String, pub title: String, pub white: String, pub black: String, pub year: u32, pub event: String, pub moves: String }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Era { pub id: String, pub name: String, pub years: String, pub stage: String, pub summary: String, pub champions: Vec<Champion>, pub games: Vec<TlGame> }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Reference { pub about: Vec<Section>, pub stages: Vec<StageRef>, pub timeline: Vec<Era> }

/// Move tokens of a movetext: move numbers and results dropped.
pub fn tokens(text: &str) -> Vec<String> {
    text.split_whitespace().map(|t| t.rsplit('.').next().unwrap_or("").to_owned()).filter(|t| !t.is_empty() && !["1-0", "0-1", "1/2-1/2", "*"].contains(&t.as_str())).collect()
}

impl Reference {
    pub fn merge(&mut self, o: Reference) {
        if !o.about.is_empty() { self.about = o.about; }
        for s in o.stages {
            let Some(b) = self.stages.iter_mut().find(|x| x.id == s.id) else { self.stages.push(s); continue };
            if !s.rating.is_empty() { b.rating = s.rating; }
            if !s.focus.is_empty() { b.focus = s.focus; }
            if !s.goals.is_empty() { b.goals = s.goals; }
            if !s.concepts.is_empty() { b.concepts = s.concepts; }
            if !s.topics.is_empty() { b.topics = s.topics; }
            if !s.exam.is_empty() { b.exam = s.exam; }
            for k in s.books { match b.books.iter_mut().find(|x| x.title == k.title) { Some(x) => { if !k.calibre.is_empty() { x.calibre = k.calibre; } if !k.notes.is_empty() { x.notes = k.notes; } } None => b.books.push(k) } }
        }
        for e in o.timeline { match self.timeline.iter_mut().find(|x| x.id == e.id) { Some(x) => *x = e, None => self.timeline.push(e) } }
    }
    /// Embedded open content, then packs; invalid games (illegal moves) are dropped and listed.
    pub fn load(embedded: &str, data: &Path, errors: &mut Vec<String>) -> Self {
        let mut r: Reference = serde_json::from_str(embedded).unwrap_or_default();
        let mut dirs = vec![data.join("content")];
        if let Some(d) = std::env::var_os("GAMBITO_CONTENT_DIR") { dirs.push(PathBuf::from(d)); }
        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(dir.join("courses")) else { continue };
            let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path().join("reference.json")).filter(|p| p.is_file()).collect();
            paths.sort();
            for p in paths { match std::fs::read_to_string(&p).map_err(anyhow::Error::from).and_then(|t| Ok(serde_json::from_str::<Reference>(&t)?)) { Ok(o) => r.merge(o), Err(e) => errors.push(format!("{}: {e:#}", p.display())) } }
        }
        for e in &mut r.timeline { e.games.retain(|g| { let ok = g.moves.is_empty() || crate::course::fens("startpos", &tokens(&g.moves)).is_ok(); if !ok { errors.push(format!("timeline game {}: illegal moves", g.id)); } ok }); }
        r
    }
}

// ---- Exit exam -------------------------------------------------------------------------------------------------------------------------------
/// What the daemon found out about the player for the auto items.
#[derive(Default)]
pub struct Facts { pub areas: BTreeMap<String, (u64, u64)>, pub sets: Vec<(String, u64, u64)>, pub history: Value, pub perfs: Value, pub today: i64, pub bots: BTreeMap<String, u64> }
impl Facts {
    /// `v`: {areas: train_progress.areas, sets: drill_sets.sets, history: rating-history, perfs: account perfs, today: days since 1970-01-01,
    /// bots: drill_bots.record ({id: [won, drawn, lost]})}
    pub fn from(v: &Value) -> Self {
        let areas = v["areas"].as_object().into_iter().flatten().map(|(k, a)| (k.clone(), (a["correct"].as_u64().unwrap_or(0), a["total"].as_u64().unwrap_or(0)))).collect();
        let sets = v["sets"].as_array().into_iter().flatten().map(|s| (s["title"].as_str().unwrap_or("").to_owned(), s["total"].as_u64().unwrap_or(0), s["mastered"].as_u64().unwrap_or(0))).collect();
        let bots = v["bots"].as_object().into_iter().flatten().map(|(k, r)| (k.clone(), r[0].as_u64().unwrap_or(0))).collect();
        Self { areas, sets, history: v["history"].clone(), perfs: v["perfs"].clone(), today: v["today"].as_i64().unwrap_or(0), bots }
    }
}
/// Days since 1970-01-01 of a civil date (month 1-12).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y }; let era = y.div_euclid(400); let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
pub const MIN_RATED_GAMES: u64 = 20;
/// Lichess rating-history of `perf`: held at `min` or more for `days` (the rating before the window counts, the points inside must all hold).
/// None when there is no history of the speed.
pub fn rating_held(history: &Value, perfs: &Value, perf: &str, min: u32, days: u32, today: i64) -> (Option<bool>, String) {
    // A provisional rating, or fewer than MIN_RATED_GAMES rated games in the speed, does not count.
    if let Some(p) = perfs.get(perf.to_lowercase()).filter(|p| p.is_object()) {
        let (games, prov) = (p["games"].as_u64().unwrap_or(0), p["prov"].as_bool().unwrap_or(false));
        if prov || games < MIN_RATED_GAMES { return (Some(false), format!("{perf} rating is provisional or has too few rated games ({games} of {MIN_RATED_GAMES} needed)")); }
    }
    let Some(points) = history.as_array().and_then(|a| a.iter().find(|p| p["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(perf)))).and_then(|p| p["points"].as_array()) else { return (None, format!("No {perf} rating history available (sign in and play rated games)")) };
    let pts: Vec<(i64, i64)> = points.iter().filter_map(|p| Some((days_from_civil(p[0].as_i64()?, p[1].as_i64()? + 1, p[2].as_i64()?), p[3].as_i64()?))).collect();
    let Some(last) = pts.last() else { return (None, format!("No {perf} rating points yet")) };
    let cutoff = today - days as i64;
    let before = pts.iter().rev().find(|p| p.0 <= cutoff).map(|p| p.1);
    let inside: Vec<i64> = pts.iter().filter(|p| p.0 > cutoff).map(|p| p.1).collect();
    let lowest = inside.iter().copied().chain(before).min().unwrap_or(last.1);
    let covered = before.is_some();
    let ok = lowest >= min as i64 && covered;
    let detail = if ok { format!("{perf} {} now; lowest in the last {days} days: {lowest}", last.1) }
        else if lowest < min as i64 { format!("{perf} {} now; lowest in the last {days} days: {lowest} (needs {min})", last.1) }
        else { format!("{perf} {} now, at {min}+ but the history is shorter than {days} days, so it cannot be verified yet", last.1) };
    (Some(ok), detail)
}
/// Auto status of one exam item: (Some(done) | None = no data, detail).
pub fn eval_item(a: &Auto, stage: &StageRef, levels: &BTreeMap<String, u8>, f: &Facts) -> (Option<bool>, String) {
    match a.kind.as_str() {
        "test" => {
            let mut parts = vec![]; let mut ok = Some(true);
            for area in &a.areas {
                match f.areas.get(area) {
                    Some((c, t)) if *t > 0 => { let pct = 100 * c / t; parts.push(format!("{area} {pct}%")); if pct < a.min as u64 { ok = ok.map(|_| false); } }
                    _ => { parts.push(format!("{area}: no result")); ok = None; }
                }
            }
            (ok, format!("{} (needs {}%)", parts.join(", "), a.min))
        }
        "rating" => rating_held(&f.history, &f.perfs, &a.perf, a.min, a.days, f.today),
        "drills" => {
            let sets: Vec<&(String, u64, u64)> = f.sets.iter().filter(|s| a.terms.iter().any(|t| s.0.to_lowercase().contains(t))).collect();
            if sets.is_empty() { return (None, format!("No drill set imported (looking for: {})", a.terms.join(", "))); }
            (Some(sets.iter().all(|s| s.1 > 0 && s.2 == s.1)), sets.iter().map(|s| format!("{} {}/{}", s.0, s.2, s.1)).collect::<Vec<_>>().join(", "))
        }
        "boss" => {
            let won = a.terms.iter().any(|id| f.bots.get(id).is_some_and(|w| *w > 0));
            let names: Vec<&str> = a.terms.iter().filter_map(|id| crate::bots::get(id).map(|b| b.name)).collect();
            (Some(won), format!("{} {}", names.join(", "), if won { "beaten" } else { "not beaten yet (drills: b)" }))
        }
        "concepts" => {
            let known: Vec<&String> = stage.concepts.iter().filter(|c| levels.contains_key(*c)).collect();
            let n = known.iter().filter(|c| levels[**c] as u32 >= a.min).count();
            (Some(!known.is_empty() && n == known.len()), format!("{n} of {} at mastery {}+", known.len(), a.min))
        }
        _ => (None, String::new()),
    }
}

// ---- Books -----------------------------------------------------------------------------------------------------------------------------------
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Chapter { pub id: String, pub title: String, pub file: String, pub game: Option<u32> }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Book { pub id: String, pub title: String, pub author: String, pub chapters: Vec<Chapter>, #[serde(skip)] pub dir: PathBuf }
fn load_books(data: &Path) -> Vec<Book> {
    let mut dirs = vec![data.join("content")];
    if let Some(d) = std::env::var_os("GAMBITO_CONTENT_DIR") { dirs.push(PathBuf::from(d)); }
    let mut out: Vec<Book> = vec![];
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir.join("books")) else { continue };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.join("book.json").is_file()).collect(); paths.sort();
        for p in paths {
            let Ok(mut b) = std::fs::read_to_string(p.join("book.json")).map_err(anyhow::Error::from).and_then(|t| Ok(serde_json::from_str::<Book>(&t)?)) else { continue };
            b.dir = p; b.chapters.retain(|c| !c.id.is_empty() && !c.id.contains(['/', '.']) && !c.file.contains(['/', '\\']) && b.dir.join(&c.file).is_file());
            if !b.id.is_empty() && !b.id.contains(['/', '.']) { out.retain(|x| x.id != b.id); out.push(b); }
        }
    }
    out
}
/// Text and image blocks of a chapter: `![[name.jpg]]` embeds become images (file URLs of `<book>/img/`).
pub fn blocks(md: &str, dir: &Path) -> Vec<Value> {
    let (mut out, mut rest) = (vec![], md);
    while let Some(at) = rest.find("![[") {
        let Some(end) = rest[at..].find("]]") else { break };
        let name = &rest[at + 3..at + end];
        if !rest[..at].trim().is_empty() { out.push(json!({"t":"text","md":rest[..at].trim()})); }
        let img = dir.join("img").join(name);
        if !name.contains(['/', '\\']) && img.is_file() { out.push(json!({"t":"img","src":format!("file://{}", img.display())})); }
        rest = &rest[at + end + 2..];
    }
    if !rest.trim().is_empty() { out.push(json!({"t":"text","md":rest.trim()})); }
    out
}
fn snippet(text: &str, q: &str) -> String {
    let lower = text.to_lowercase(); let at = lower.find(q).unwrap_or(0);
    let chars: Vec<char> = text.chars().collect(); let at = lower[..at].chars().count();
    let (a, b) = (at.saturating_sub(40), (at + q.chars().count() + 60).min(chars.len()));
    chars[a..b].iter().collect::<String>().replace('\n', " ")
}

// ---- State and commands ----------------------------------------------------------------------------------------------------------------------
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct State { exam: BTreeMap<String, bool>, bookmarks: BTreeMap<String, (String, f64)> }
/// What the commands need from the course module.
pub struct Ctx<'a> { pub course: Option<&'a Course>, pub concepts: &'a BTreeMap<String, Concept>, pub lessons: &'a BTreeMap<String, Lesson>, pub levels: BTreeMap<String, u8> }
pub struct Refs { pub reference: Reference, books: Vec<Book>, notes: Mutex<BTreeMap<String, String>>, state: Mutex<State>, notes_path: PathBuf, state_path: PathBuf }
fn write(path: &Path, v: &impl Serialize) -> Result<()> {
    crate::private_dir(path.parent().context("Missing data folder")?)?;
    let tmp = path.with_extension("tmp"); std::fs::write(&tmp, serde_json::to_vec(v)?)?; std::fs::rename(tmp, path)?; Ok(())
}
impl Refs {
    pub fn load(data: &Path, embedded: &str, errors: &mut Vec<String>) -> Result<Self> {
        let read = |n: &str| -> Result<Option<Vec<u8>>> { let p = data.join(n); Ok(if p.exists() { Some(std::fs::read(p)?) } else { None }) };
        let notes = match read("notes.json")? { Some(b) => serde_json::from_slice(&b).context("Invalid notes file; kept for recovery")?, None => BTreeMap::new() };
        let state = match read("reference.json")? { Some(b) => serde_json::from_slice(&b).context("Invalid reference progress file; kept for recovery")?, None => State::default() };
        Ok(Self { reference: Reference::load(embedded, data, errors), books: load_books(data), notes: Mutex::new(notes), state: Mutex::new(state), notes_path: data.join("notes.json"), state_path: data.join("reference.json") })
    }
    fn stage_view(&self, s: &StageRef, ctx: &Ctx, f: &Facts, st: &State) -> Value {
        let cs = ctx.course.and_then(|c| c.stages.iter().find(|x| x.id == s.id));
        let exam: Vec<Value> = s.exam.iter().map(|e| {
            let key = format!("{}:{}", s.id, e.id);
            let (ok, detail) = e.auto.as_ref().map_or((None, String::new()), |a| eval_item(a, s, &ctx.levels, f));
            let auto = e.auto.as_ref().is_some_and(|a| ["test", "rating", "drills", "concepts", "boss"].contains(&a.kind.as_str()));
            let checked = st.exam.get(&key).copied().unwrap_or(false);
            json!({"id":e.id,"text":e.text,"auto":auto,"ok":ok,"detail":detail,"checked":checked,"done":if auto && ok.is_some() { ok == Some(true) } else { checked }})
        }).collect();
        json!({"id":s.id,"title":cs.map_or("", |c| &c.title),"season":cs.map_or("", |c| &c.season),"intro":cs.map_or("", |c| &c.intro),"units":cs.map_or(0, |c| c.units.len()),"rating":s.rating,"focus":s.focus,"goals":s.goals,"topics":s.topics,
            "concepts":s.concepts.iter().filter_map(|id| ctx.concepts.get(id).map(|c| json!({"id":id,"name":c.name,"mastery":ctx.levels.get(id).copied().unwrap_or(0)}))).collect::<Vec<_>>(),
            "books":s.books,"exam":exam,"exam_done":exam.iter().filter(|e| e["done"] == true).count()})
    }
    pub async fn handle(&self, req: &Value, ctx: &Ctx<'_>) -> Result<Value> {
        let text = |k: &str| req[k].as_str().unwrap_or("");
        match text("cmd") {
            "ref_about" => Ok(json!({"about":self.reference.about})),
            "ref_list" => Ok(json!({"stages":self.reference.stages.iter().map(|s| { let v = self.stage_view(s, ctx, &Facts::default(), &State::default());
                json!({"id":s.id,"title":v["title"],"season":v["season"],"rating":s.rating,"focus":s.focus,"units":v["units"],"exam_total":s.exam.len()}) }).collect::<Vec<_>>(),"about":!self.reference.about.is_empty()})),
            "ref_stage" => {
                let s = self.reference.stages.iter().find(|s| s.id == text("stage")).context("Stage not found")?;
                Ok(json!({"stage":self.stage_view(s, ctx, &Facts::from(&req["facts"]), &*self.state.lock().await)}))
            }
            "ref_exam_set" => {
                let s = self.reference.stages.iter().find(|s| s.id == text("stage")).context("Stage not found")?;
                let e = s.exam.iter().find(|e| e.id == text("item")).context("Exam item not found")?;
                let mut st = self.state.lock().await; st.exam.insert(format!("{}:{}", s.id, e.id), req["checked"] == true); write(&self.state_path, &*st)?; Ok(json!({}))
            }
            "ref_timeline" => Ok(json!({"eras":self.reference.timeline.iter().map(|e| {
                let mut v = serde_json::to_value(e).unwrap_or_default();
                for (g, gv) in e.games.iter().zip(v["games"].as_array_mut().into_iter().flatten()) { if !g.moves.is_empty() { gv["moves"] = json!(tokens(&g.moves)); gv["fens"] = json!(crate::course::fens("startpos", &tokens(&g.moves)).unwrap_or_default()); } else { gv["moves"] = json!([]); } }
                v }).collect::<Vec<_>>()})),
            "note_get" => Ok(json!({"key":text("key"),"text":self.notes.lock().await.get(text("key")).cloned().unwrap_or_default()})),
            "note_set" => {
                let (key, body) = (text("key"), text("text")); if key.is_empty() || key.len() > 200 { bail!("Bad note key"); } if body.len() > 20_000 { bail!("The note is too long"); }
                let mut n = self.notes.lock().await;
                if body.trim().is_empty() { n.remove(key); } else { n.insert(key.to_owned(), body.to_owned()); }
                write(&self.notes_path, &*n)?; Ok(json!({"key":key,"text":body}))
            }
            "note_list" => Ok(json!({"notes":self.notes.lock().await.iter().map(|(k, t)| json!({"key":k,"text":t})).collect::<Vec<_>>()})),
            "book_list" => { let st = self.state.lock().await; Ok(json!({"books":self.books.iter().map(|b| json!({"id":b.id,"title":b.title,"author":b.author,"chapters":b.chapters.len(),"bookmark":st.bookmarks.get(&b.id).map(|m| json!({"chapter":m.0,"pos":m.1}))})).collect::<Vec<_>>()})) }
            "book_get" => {
                let b = self.books.iter().find(|b| b.id == text("book")).context("Book not found")?;
                Ok(json!({"book":{"id":b.id,"title":b.title,"author":b.author,"chapters":b.chapters},"bookmark":self.state.lock().await.bookmarks.get(&b.id).map(|m| json!({"chapter":m.0,"pos":m.1}))}))
            }
            "book_chapter" => {
                let b = self.books.iter().find(|b| b.id == text("book")).context("Book not found")?;
                let c = b.chapters.iter().find(|c| c.id == text("chapter")).context("Chapter not found")?;
                Ok(json!({"book":b.id,"chapter":c,"blocks":blocks(&std::fs::read_to_string(b.dir.join(&c.file))?, &b.dir)}))
            }
            "book_bookmark" => {
                let b = self.books.iter().find(|b| b.id == text("book")).context("Book not found")?;
                if !b.chapters.iter().any(|c| c.id == text("chapter")) { bail!("Chapter not found"); }
                let mut st = self.state.lock().await; st.bookmarks.insert(b.id.clone(), (text("chapter").to_owned(), req["pos"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0))); write(&self.state_path, &*st)?; Ok(json!({}))
            }
            "search_all" => {
                let q = text("q").trim().to_lowercase(); if q.chars().count() < 2 { return Ok(json!({"results":[]})); }
                let has = |t: &str| t.to_lowercase().contains(&q);
                let mut out: Vec<Value> = vec![];
                let mut add = |kind: &str, id: String, title: String, snip: String| { if out.iter().filter(|r| r["kind"] == kind).count() < 8 { out.push(json!({"kind":kind,"id":id,"title":title,"snippet":snip})); } };
                for s in &self.reference.stages { let v = self.stage_view(s, ctx, &Facts::default(), &State::default());
                    let hay = format!("{} {} {} {} {}", v["title"].as_str().unwrap_or(""), v["season"].as_str().unwrap_or(""), v["intro"].as_str().unwrap_or(""), s.focus, s.goals.join(" "));
                    if has(&hay) { add("stage", s.id.clone(), format!("{} · {}", v["title"].as_str().unwrap_or(""), v["season"].as_str().unwrap_or("")), snippet(&hay, &q)); } }
                for c in ctx.concepts.values() { if has(&c.name) || has(&c.definition) { add("concept", c.id.clone(), c.name.clone(), snippet(&c.definition, &q)); } }
                for l in ctx.lessons.values().filter(|l| !l.checkpoint) { if has(&l.title) { add("lesson", l.id.clone(), l.title.clone(), String::new()); } }
                for b in &self.books { for c in &b.chapters {
                    let body = std::fs::read_to_string(b.dir.join(&c.file)).unwrap_or_default();
                    if has(&c.title) || has(&body) { add("book", format!("{}/{}", b.id, c.id), format!("{} · {}", b.title, c.title), snippet(&body, &q)); } } }
                for (k, t) in self.notes.lock().await.iter() { if has(t) { add("note", k.clone(), k.replace(':', " · "), snippet(t, &q)); } }
                for s in req["studies"].as_array().into_iter().flatten() { if has(s["title"].as_str().unwrap_or("")) { add("study", s["id"].as_str().unwrap_or("").to_owned(), s["title"].as_str().unwrap_or("").to_owned(), String::new()); } }
                Ok(json!({"results":out}))
            }
            _ => bail!("Unknown reference command"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stage() -> StageRef { StageRef { id: "1".into(), concepts: vec!["a".into(), "b".into()], ..Default::default() } }
    fn auto(kind: &str) -> Auto { Auto { kind: kind.into(), areas: vec!["tactics".into(), "endgame".into()], min: 70, perf: "Rapid".into(), days: 30, terms: vec!["classic".into(), "silman".into()] } }
    #[test]
    fn embedded_reference_is_valid() {
        let mut errors = vec![]; let r = Reference::load(include_str!("../content/courses/xadrez/reference.json"), Path::new("/nonexistent"), &mut errors);
        assert!(errors.is_empty(), "{errors:?}"); assert_eq!(r.stages.len(), 6); assert_eq!(r.timeline.len(), 7); assert_eq!(r.about.len(), 4);
        assert!(r.timeline.iter().flat_map(|e| &e.games).any(|g| g.id == "immortal" && !g.moves.is_empty()));
        assert!(r.stages.iter().all(|s| s.books.iter().all(|b| b.calibre.is_empty())), "no Calibre ids in the open content");
    }
    #[test]
    fn illegal_timeline_games_are_dropped() {
        let mut r = Reference { timeline: vec![Era { id: "e".into(), games: vec![TlGame { id: "ok".into(), moves: "1.e4 e5".into(), ..Default::default() }, TlGame { id: "bad".into(), moves: "1.e4 e4".into(), ..Default::default() }], ..Default::default() }], ..Default::default() };
        let mut errors = vec![];
        for e in &mut r.timeline { e.games.retain(|g| { let ok = crate::course::fens("startpos", &tokens(&g.moves)).is_ok(); if !ok { errors.push(g.id.clone()); } ok }); }
        assert_eq!(errors, ["bad"]); assert_eq!(r.timeline[0].games.len(), 1);
    }
    #[test]
    fn exam_test_scores_drills_and_concepts_tick_automatically() {
        let f = Facts::from(&json!({"areas":{"tactics":{"correct":8,"total":10},"endgame":{"correct":6,"total":10}},"sets":[{"title":"Classic endgames","total":5,"mastered":5},{"title":"Silman 1-2","total":16,"mastered":15}]}));
        let st = stage(); let lv = BTreeMap::from([("a".to_owned(), 3u8), ("b".to_owned(), 1)]);
        let (ok, d) = eval_item(&auto("test"), &st, &lv, &f); assert_eq!(ok, Some(false)); assert!(d.contains("endgame 60%"));
        let boss = Auto { kind: "boss".into(), terms: vec!["boss-1".into()], ..Default::default() };
        assert_eq!(eval_item(&boss, &st, &lv, &f).0, Some(false));
        let won = Facts::from(&json!({"bots":{"boss-1":[1,0,2]}}));
        let (ok, d) = eval_item(&boss, &st, &lv, &won); assert_eq!(ok, Some(true)); assert!(d.contains("The Gatekeeper beaten"));
        let mut hi = Facts::from(&json!({"areas":{"tactics":{"correct":8,"total":10},"endgame":{"correct":7,"total":10}}})); hi.sets = f.sets.clone();
        assert_eq!(eval_item(&auto("test"), &st, &lv, &hi).0, Some(true));
        assert_eq!(eval_item(&auto("test"), &st, &lv, &Facts::default()).0, None, "no test taken yet");
        assert_eq!(eval_item(&auto("drills"), &st, &lv, &f).0, Some(false), "one Silman drill is not mastered yet");
        hi.sets[1].2 = 16; assert_eq!(eval_item(&auto("drills"), &st, &lv, &hi).0, Some(true));
        assert_eq!(eval_item(&Auto { terms: vec!["nothing".into()], ..auto("drills") }, &st, &lv, &f).0, None);
        let mut c = auto("concepts"); c.min = 1; assert_eq!(eval_item(&c, &st, &lv, &f).0, Some(true)); c.min = 2; let (ok, d) = eval_item(&c, &st, &lv, &f); assert_eq!(ok, Some(false)); assert_eq!(d, "1 of 2 at mastery 2+");
    }
    #[test]
    fn rating_must_hold_for_the_whole_window() {
        let today = days_from_civil(2026, 12, 16);
        let ok_perfs = json!({"rapid":{"games":50,"prov":false}});
        let h = |pts: Value| json!([{"name":"Rapid","points":pts}]);
        // 1200 reached on 2026-10-01 (month is 0-based in the Lichess history), never lower since
        assert_eq!(rating_held(&h(json!([[2026,8,1,1210],[2026,10,20,1260]])), &ok_perfs, "Rapid", 1200, 30, today).0, Some(true));
        assert_eq!(rating_held(&h(json!([[2026,8,1,1210],[2026,10,20,1180]])), &ok_perfs, "Rapid", 1200, 30, today).0, Some(false), "a dip inside the window");
        assert_eq!(rating_held(&h(json!([[2026,8,1,1100],[2026,11,10,1210]])), &ok_perfs, "Rapid", 1200, 30, today).0, Some(false), "reached only 6 days ago");
        let (ok, d) = rating_held(&h(json!([[2026,11,10,1210]])), &ok_perfs, "Rapid", 1200, 30, today); assert_eq!(ok, Some(false)); assert!(d.contains("cannot be verified"));
        assert_eq!(rating_held(&json!([]), &ok_perfs, "Rapid", 1200, 30, today).0, None);
        let good = h(json!([[2026,8,1,2100],[2026,10,20,2120]]));
        assert_eq!(rating_held(&good, &json!({"rapid":{"games":8,"prov":true,"rating":2120}}), "Rapid", 2000, 30, today).0, Some(false), "provisional, 8 games");
        assert_eq!(rating_held(&good, &json!({"rapid":{"games":19,"prov":false}}), "Rapid", 2000, 30, today).0, Some(false), "under 20 games");
        assert_eq!(rating_held(&good, &json!({"rapid":{"games":20,"prov":false}}), "Rapid", 2000, 30, today).0, Some(true));
    }
    #[test]
    fn chapter_blocks_split_images_and_search_snippets() {
        let dir = tempfile::tempdir().unwrap(); std::fs::create_dir(dir.path().join("img")).unwrap(); std::fs::write(dir.path().join("img/a.jpg"), b"x").unwrap();
        let b = blocks("before\n\n![[a.jpg]]\n\nafter ![[missing.jpg]] end", dir.path());
        assert_eq!(b.iter().map(|v| v["t"].as_str().unwrap()).collect::<Vec<_>>(), ["text", "img", "text", "text"]);
        assert!(b[1]["src"].as_str().unwrap().ends_with("/img/a.jpg"));
        assert!(snippet("The knight forks the king and queen", "forks").contains("forks"));
    }
    #[tokio::test]
    async fn notes_exam_marks_books_and_search_work_end_to_end() {
        let data = tempfile::tempdir().unwrap();
        let book = data.path().join("content/books/b"); std::fs::create_dir_all(&book).unwrap();
        std::fs::write(book.join("book.json"), r#"{"id":"b","title":"Test Book","chapters":[{"id":"c1","title":"Game 1 — X","file":"c1.md","game":1}]}"#).unwrap();
        std::fs::write(book.join("c1.md"), "# Game 1\n\nA zwischenzug appears.").unwrap();
        let mut errors = vec![]; let refs = Refs::load(data.path(), include_str!("../content/courses/xadrez/reference.json"), &mut errors).unwrap();
        let ctx = Ctx { course: None, concepts: &BTreeMap::new(), lessons: &BTreeMap::new(), levels: BTreeMap::new() };
        refs.handle(&json!({"cmd":"note_set","key":"concept:garfo","text":"my zwischenzug trick"}), &ctx).await.unwrap();
        assert!(refs.handle(&json!({"cmd":"note_set","key":"","text":"x"}), &ctx).await.is_err());
        let found = refs.handle(&json!({"cmd":"search_all","q":"zwischenzug","studies":[{"id":"s1","title":"Zwischenzug drill"}]}), &ctx).await.unwrap();
        let kinds: Vec<&str> = found["results"].as_array().unwrap().iter().map(|r| r["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["book", "note", "study"]);
        refs.handle(&json!({"cmd":"ref_exam_set","stage":"1","item":"e4","checked":true}), &ctx).await.unwrap();
        let s = refs.handle(&json!({"cmd":"ref_stage","stage":"1","facts":{}}), &ctx).await.unwrap();
        let e4 = s["stage"]["exam"].as_array().unwrap().iter().find(|e| e["id"] == "e4").unwrap(); assert_eq!(e4["done"], true); assert_eq!(e4["auto"], false);
        refs.handle(&json!({"cmd":"book_bookmark","book":"b","chapter":"c1","pos":0.4}), &ctx).await.unwrap();
        // reload: notes, exam marks and bookmarks persist
        let again = Refs::load(data.path(), "{}", &mut errors).unwrap();
        assert_eq!(again.handle(&json!({"cmd":"note_get","key":"concept:garfo"}), &ctx).await.unwrap()["text"], "my zwischenzug trick");
        assert_eq!(again.handle(&json!({"cmd":"book_list"}), &ctx).await.unwrap()["books"][0]["bookmark"]["pos"], 0.4);
        assert_eq!(again.handle(&json!({"cmd":"book_chapter","book":"b","chapter":"../x"}), &ctx).await.is_err(), true);
        assert_eq!(again.handle(&json!({"cmd":"note_set","key":"concept:garfo","text":""}), &ctx).await.unwrap()["text"], "");
        assert_eq!(again.handle(&json!({"cmd":"note_list"}), &ctx).await.unwrap()["notes"].as_array().unwrap().len(), 0);
    }
}
