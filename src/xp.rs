//! XP ledger, daily goal and streak ("Duolingo for chess"). Data: `xp.json`. No hearts, no penalties:
//! a missed day only ends the streak, which a freeze can absorb or a double-goal day can repair.
//!
//! XP table (one place; `reward` maps daemon commands to it, `game_xp` maps finished games):
//!   guess-the-move correct 2 | review card graded 3 (again 1) | Woodpecker/visualization puzzle solved 5, cycle finished +10
//!   visualization question 1-2 | calculation check passed 5 | placement-test answer 3 (wrong 1), test finished +10
//!   drill success 12 (other end 3) | Lichess puzzle solved 5 | finished game bullet 5, blitz 10, rapid 20, classical 30,
//!   correspondence 20, local 10 (at least 6 plies) | quick session done 5, perfect +10 | course lesson finished 10, perfect (full credit on every step) +10; replay of a finished lesson 2
//!   (a drill step in a lesson also earns the drill XP above) | unit completed +25 | concept mastered (level 5) +20 | review lesson finished 5
//! Lichess games/puzzles played outside Gambito are synced (`fetch`/`apply`) and deduped by id with the in-app ones.
use crate::game::{Game, now_ms};
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::{BTreeMap, BTreeSet}, path::Path};

pub const GOALS: [(&str, u32); 3] = [("casual", 10), ("regular", 30), ("intense", 60)];
const DEFAULT_GOAL: u32 = 30;
const FREEZE_EVERY: u32 = 7;
const MAX_FREEZES: u8 = 2;

pub fn goal_xp(level: &str) -> Option<u32> { GOALS.iter().find(|g| g.0 == level).map(|g| g.1) }
pub fn game_xp(speed: Option<&str>) -> u32 { match speed { Some("bullet" | "ultraBullet") => 5, Some("blitz") => 10, Some("rapid") => 20, Some("classical") => 30, Some("correspondence") => 20, _ => 10 } }

/// XP for a finished command: (kind, xp). Only called after the command succeeded.
pub fn reward(req: &Value, r: &Value) -> Vec<(&'static str, u32)> {
    let yes = |v: &Value| v == &Value::Bool(true);
    let mut out = vec![];
    match req["cmd"].as_str().unwrap_or("") {
        "study_try" if req["mode"] != "review" && yes(&r["correct"]) => out.push(("guess", 2)),
        "study_grade" => out.push(("review", if req["grade"] == "again" { 1 } else { 3 })),
        "train_wp_answer" => { if yes(&r["solved"]) { out.push(("puzzle", 5)); } if !r["finished"].is_null() { out.push(("cycle", 10)); } }
        "train_vis_check" => match req["kind"].as_str().unwrap_or("") {
            "puzzle" if yes(&r["solved"]) => out.push(("puzzle", 5)),
            "square" | "piece_at" if yes(&r["correct"]) => out.push(("visualize", 1)),
            "next" if yes(&r["correct"]) => out.push(("visualize", 2)),
            _ => {}
        },
        "train_calc_check" if yes(&r["ok"]) => out.push(("calculation", 5)),
        "train_test_answer" => { out.push(("test", if yes(&r["correct"]) { 3 } else { 1 })); if !r["attempt"].is_null() { out.push(("test-done", 10)); } }
        "train_own_review" if yes(&r["correct"]) => { out.push(("own", 4)); if yes(&r["fixed"]) { out.push(("fixed", 15)); } }
        "course_review" if yes(&r["mastered"]) => out.push(("mastered", 20)),
        "lesson_finish" if yes(&r["review"]) => { out.push(("course-review", 5)); for _ in r["mastered"].as_array().into_iter().flatten() { out.push(("mastered", 20)); } }
        "lesson_finish" if yes(&r["replay"]) => out.push(("lesson-replay", 2)),
        "lesson_finish" => { out.push(("lesson", 10)); if yes(&r["perfect"]) { out.push(("lesson-perfect", 10)); } if !r["unit_completed"].is_null() { out.push(("unit", 25)); } }
        "drill_move" | "drill_resign" => {
            match r["result"]["outcome"].as_str() { Some("success") => out.push(("drill", 12)), Some(_) => out.push(("drill", 3)), None => {} }
            if yes(&r["first_win"]) { out.push(if yes(&r["boss"]) { ("boss", 50) } else { ("bot", 30) }); }
        }
        _ => {}
    }
    out
}

// Local calendar days: the timezone offset is looked up per timestamp, so DST changes keep days right.
#[repr(C)]
struct Tm { sec: i32, min: i32, hour: i32, mday: i32, mon: i32, year: i32, wday: i32, yday: i32, isdst: i32, gmtoff: i64, zone: *const u8 }
unsafe extern "C" { fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm; }
fn local_offset(secs: i64) -> i64 {
    let mut tm = std::mem::MaybeUninit::<Tm>::zeroed();
    // SAFETY: localtime_r fills the zeroed struct (glibc layout) and returns null on failure.
    unsafe { if localtime_r(&secs, tm.as_mut_ptr()).is_null() { 0 } else { tm.assume_init().gmtoff } }
}
#[derive(Clone, Copy)]
pub struct Clock { pub now_ms: u64, offset: Option<i64> }
impl Clock {
    /// The system clock; GAMBITO_XP_NOW_MS pins it (tests of day changes without touching the system time).
    pub fn system() -> Self { Self { now_ms: std::env::var("GAMBITO_XP_NOW_MS").ok().and_then(|v| v.parse().ok()).unwrap_or_else(now_ms), offset: None } }
    #[cfg(test)]
    pub fn fixed(now_ms: u64, offset_secs: i64) -> Self { Self { now_ms, offset: Some(offset_secs) } }
    fn off(&self, ms: u64) -> i64 { self.offset.unwrap_or_else(|| local_offset((ms / 1000) as i64)) }
    pub fn day(&self, ms: u64) -> i64 { ((ms / 1000) as i64 + self.off(ms)).div_euclid(86_400) }
    pub fn today(&self) -> i64 { self.day(self.now_ms) }
    fn secs_into_day(&self) -> u32 { ((self.now_ms / 1000) as i64 + self.off(self.now_ms)).rem_euclid(86_400) as u32 }
    fn day_start_ms(&self, day: i64) -> u64 { ((day * 86_400 - self.off((day * 86_400 + 43_200).max(0) as u64 * 1000)).max(0) as u64) * 1000 }
}
/// YYYY-MM-DD of a day number (days since 1970-01-01).
pub fn date_of(day: i64) -> String {
    let z = day + 719_468; let era = z.div_euclid(146_097); let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153; let d = doy - (153 * mp + 2) / 5 + 1; let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + (m <= 2) as i64)
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct Ev { at: u64, kind: String, xp: u32 }
#[derive(Clone, Serialize, Deserialize)]
struct Reminder { enabled: bool, time: String, notified: i64 }
impl Default for Reminder { fn default() -> Self { Self { enabled: false, time: "19:00".into(), notified: i64::MIN } } }
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Ledger {
    version: u32,
    /// Activity before this moment is never backfilled (start of the local day the ledger was created).
    since: u64,
    level: String,
    /// (first day, XP goal) in effect from that day on.
    goals: Vec<(i64, u32)>,
    days: BTreeMap<i64, u32>,
    seen: BTreeSet<String>,
    recent: Vec<Ev>,
    reminder: Reminder,
    games_sync: u64,
    puzzles_sync: u64,
    last_sync: u64,
    sync_status: String,
    puzzle_status: String,
    /// Times each kind was earned (achievements count perfect lessons, units… from it); seeded from `recent` for older ledgers.
    #[serde(default)]
    kinds: BTreeMap<String, u32>,
}
/// Lichess activity fetched outside the lock: (id, speed, at) games and (id, at) solved puzzles.
#[derive(Default)]
pub struct Fetched { pub games: Vec<(String, Option<String>, u64)>, pub puzzles: Vec<(String, u64)>, games_next: Option<u64>, puzzles_next: Option<u64>, puzzle_status: String }

#[derive(Clone, Default)]
struct Sim { streak: u32, best: u32, freezes: u8, frozen: BTreeSet<i64>, repaired: BTreeSet<i64>, pending: Option<(i64, u32)> }

impl Ledger {
    pub fn load(path: &Path, clock: &Clock) -> Result<Self> {
        if !path.exists() { return Ok(Self::fresh(clock)); }
        let l: Self = serde_json::from_slice(&std::fs::read(path)?).map_err(|e| anyhow::anyhow!("Invalid xp file; kept for recovery: {e}"))?;
        if l.version != 1 { bail!("Unsupported xp version"); }
        let mut l = l; if l.kinds.is_empty() { for e in &l.recent { *l.kinds.entry(e.kind.clone()).or_default() += 1; } }
        Ok(l)
    }
    fn fresh(clock: &Clock) -> Self { Self { version: 1, since: clock.day_start_ms(clock.today()), level: "regular".into(), goals: vec![(clock.today(), DEFAULT_GOAL)], ..Self::default() } }
    pub fn save(&self, path: &Path) -> Result<()> {
        crate::private_dir(path.parent().ok_or_else(|| anyhow::anyhow!("Missing data folder"))?)?;
        let tmp = path.with_extension("tmp"); std::fs::write(&tmp, serde_json::to_vec(self)?)?; std::fs::rename(tmp, path)?; Ok(())
    }
    fn goal_on(&self, day: i64) -> u32 { self.goals.iter().rev().find(|g| g.0 <= day).or(self.goals.first()).map(|g| g.1).unwrap_or(DEFAULT_GOAL) }
    pub fn kinds(&self) -> &BTreeMap<String, u32> { &self.kinds }
    pub fn today_xp(&self, clock: &Clock) -> u32 { self.days.get(&clock.today()).copied().unwrap_or(0) }
    pub fn set_goal(&mut self, clock: &Clock, level: &str) -> Result<()> {
        let Some(xp) = goal_xp(level) else { bail!("Goal must be casual, regular or intense") };
        self.level = level.into(); let today = clock.today();
        self.goals.retain(|g| g.0 < today); self.goals.push((today, xp)); Ok(())
    }
    pub fn set_reminder(&mut self, enabled: Option<bool>, time: Option<&str>) -> Result<()> {
        if let Some(t) = time {
            let ok = t.split_once(':').is_some_and(|(h, m)| h.len() == 2 && m.len() == 2 && h.parse::<u32>().is_ok_and(|h| h < 24) && m.parse::<u32>().is_ok_and(|m| m < 60));
            if !ok { bail!("Use a time like 19:30"); }
            self.reminder.time = t.into();
        }
        if let Some(e) = enabled { self.reminder.enabled = e; }
        Ok(())
    }
    /// Adds XP at `at`; a repeated `key` (game or puzzle id) is ignored. Returns the XP actually added.
    pub fn award(&mut self, clock: &Clock, at: u64, kind: &str, xp: u32, key: Option<String>) -> u32 {
        if xp == 0 { return 0; }
        if let Some(k) = key && !self.seen.insert(k) { return 0; }
        *self.days.entry(clock.day(at)).or_default() += xp; *self.kinds.entry(kind.into()).or_default() += 1;
        self.recent.push(Ev { at, kind: kind.into(), xp }); let n = self.recent.len(); if n > 200 { self.recent.drain(..n - 200); }
        xp
    }
    /// Awards for a command reply and returns the "xp" summary to attach, if anything was earned.
    pub fn reward(&mut self, clock: &Clock, req: &Value, reply: &Value) -> Option<Value> {
        let before = self.today_xp(clock);
        let gained: u32 = reward(req, reply).into_iter().map(|(k, xp)| self.award(clock, clock.now_ms, k, xp, None)).sum();
        (gained > 0).then(|| self.brief(clock, gained, before))
    }
    pub fn brief(&self, clock: &Clock, gained: u32, before: u32) -> Value {
        let (today, goal) = (self.today_xp(clock), self.goal_on(clock.today()));
        json!({"gained": gained, "today": today, "goal": goal, "reached": before < goal && today >= goal, "streak": self.sim(clock).1.streak})
    }
    /// Finished games (any source) and solved puzzles from Gambito's own list, once each.
    pub fn scan_games(&mut self, clock: &Clock, games: &[Game]) -> u32 {
        let mut total = 0; let start = self.since;
        for g in games.iter().filter(|g| !g.analysis && g.updated_ms >= start) {
            if g.puzzle.is_some() {
                if g.status == "solved" && let Some(id) = g.puzzle.as_ref().and_then(|p| p["id"].as_str()) { total += self.award(clock, g.updated_ms, "puzzle", 5, Some(format!("puzzle:{id}"))); }
            } else if (g.color.is_some() || !g.online) && !matches!(g.status.as_str(), "started" | "created" | "aborted" | "noStart") && g.moves.len() >= 6 {
                total += self.award(clock, g.updated_ms, "game", game_xp(g.speed.as_deref()), Some(format!("game:{}", g.id)));
            }
        }
        total
    }
    /// Merges synced Lichess activity.
    pub fn apply(&mut self, clock: &Clock, f: Fetched) -> u32 {
        let mut total = 0;
        for (id, speed, at) in &f.games { if *at >= self.since { total += self.award(clock, *at, "game", game_xp(speed.as_deref()), Some(format!("game:{id}"))); } }
        for (id, at) in &f.puzzles { if *at >= self.since { total += self.award(clock, *at, "puzzle", 5, Some(format!("puzzle:{id}"))); } }
        if let Some(n) = f.games_next { self.games_sync = n; }
        if let Some(n) = f.puzzles_next { self.puzzles_sync = n; }
        self.last_sync = clock.now_ms; self.puzzle_status = f.puzzle_status; self.sync_status = "ok".into();
        total
    }
    pub fn sync_failed(&mut self, clock: &Clock, why: &str) { self.last_sync = clock.now_ms; self.sync_status = why.into(); }
    pub fn sync_pointers(&self) -> (u64, u64) { (self.games_sync.max(self.since), self.puzzles_sync.max(self.since)) }

    fn step(&self, sim: &mut Sim, day: i64, closed: bool) {
        let (xp, goal) = (self.days.get(&day).copied().unwrap_or(0), self.goal_on(day));
        if xp >= goal {
            match sim.pending { Some((b, s)) if b == day - 1 && xp >= 2 * goal => { sim.streak = s + 1; sim.repaired.insert(day); } _ => sim.streak += 1 }
            sim.pending = None; sim.best = sim.best.max(sim.streak);
            if sim.streak % FREEZE_EVERY == 0 && sim.freezes < MAX_FREEZES { sim.freezes += 1; }
        } else if closed {
            if sim.streak > 0 && sim.freezes > 0 { sim.freezes -= 1; sim.frozen.insert(day); }
            else { sim.pending = (sim.streak > 0).then_some((day, sim.streak)); sim.streak = 0; }
        }
    }
    /// Streak state through yesterday, then today applied on a copy (so an unmet today never breaks anything).
    fn sim(&self, clock: &Clock) -> (Sim, Sim) {
        let today = clock.today(); let mut s = Sim::default();
        if let Some(first) = self.days.keys().next().copied() { for d in first..today { self.step(&mut s, d, true); } }
        let mut t = s.clone(); self.step(&mut t, today, false); (s, t)
    }
    pub fn status(&self, clock: &Clock) -> Value {
        let today = clock.today(); let (yesterday, now) = self.sim(clock);
        let (xp, goal) = (self.today_xp(clock), self.goal_on(today)); let met = xp >= goal;
        let repair = yesterday.pending.filter(|p| p.0 == today - 1 && xp < 2 * goal).map(|(_, s)| json!({"need": 2 * goal, "restores": s + 1}));
        let history: Vec<Value> = (today - 29..=today).map(|d| { let (xp, g) = (self.days.get(&d).copied().unwrap_or(0), self.goal_on(d)); json!({"date": date_of(d), "xp": xp, "goal": g, "met": xp >= g, "frozen": now.frozen.contains(&d), "repaired": now.repaired.contains(&d)}) }).collect();
        json!({"date": date_of(today), "today": xp, "goal": goal, "level": self.level, "met": met, "streak": now.streak, "best_streak": now.best.max(yesterday.best), "at_risk": !met && yesterday.streak > 0,
            "freezes": now.freezes, "repair": repair, "history": history, "total": self.days.values().sum::<u32>(),
            "reminder": {"enabled": self.reminder.enabled, "time": self.reminder.time},
            "lichess": {"status": self.sync_status, "puzzles": self.puzzle_status, "last_sync": self.last_sync}})
    }
    /// True once per day when the reminder time has passed and the goal is still open.
    pub fn reminder_due(&mut self, clock: &Clock) -> Option<String> {
        let (h, m) = self.reminder.time.split_once(':')?; let at = h.parse::<u32>().ok()? * 3600 + m.parse::<u32>().ok()? * 60;
        let (today, xp, goal) = (clock.today(), self.today_xp(clock), self.goal_on(clock.today()));
        if !self.reminder.enabled || self.reminder.notified == today || clock.secs_into_day() < at || xp >= goal { return None; }
        self.reminder.notified = today; Some(format!("Daily goal: {xp}/{goal} XP — quick session?"))
    }
}

/// Lichess activity since the pointers: finished games (export, oldest first) and solved puzzles (needs puzzle:read).
/// One request at a time; a 429 waits a minute and then gives up until the next sync.
pub async fn fetch(api: &crate::lichess::Api, user: &str, games_since: u64, puzzles_since: u64) -> Result<Fetched> {
    let mut f = Fetched::default(); let mut since = games_since; let mut oldest_open: Option<u64> = None; let mut newest = None;
    for page in 0..5 {
        if page > 0 { tokio::time::sleep(std::time::Duration::from_secs(2)).await; }
        let items = limited(api, format!("/api/games/user/{user}?since={since}&max=100&sort=dateAsc&moves=false&tags=false&clocks=false&evals=false&opening=false")).await?;
        let n = items.len();
        for g in &items {
            let (Some(id), Some(created)) = (g["id"].as_str(), g["createdAt"].as_u64()) else { continue };
            newest = Some(newest.unwrap_or(0).max(created));
            match g["status"].as_str().unwrap_or("") {
                "created" | "started" => oldest_open = Some(oldest_open.map_or(created, |o: u64| o.min(created))),
                "aborted" | "noStart" => {}
                _ => f.games.push((id.into(), g["speed"].as_str().map(str::to_owned), g["lastMoveAt"].as_u64().unwrap_or(created))),
            }
        }
        if n < 100 { break; }
        since = newest.unwrap_or(since) + 1;
    }
    f.games_next = oldest_open.or(newest.map(|n| n + 1));
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    match limited(api, "/api/puzzle/activity?max=100".into()).await {
        Ok(items) => {
            for p in items.iter().filter(|p| p["win"] == true) { if let (Some(id), Some(at)) = (p["puzzle"]["id"].as_str(), p["date"].as_u64()) && at > puzzles_since { f.puzzles.push((id.into(), at)); } }
            f.puzzles_next = items.iter().filter_map(|p| p["date"].as_u64()).max(); f.puzzle_status = "ok".into();
        }
        Err(e) if e.to_string().contains("ermission") || e.to_string().contains("denied") => f.puzzle_status = "token lacks puzzle:read; sign in again to count Lichess puzzles".into(),
        Err(e) => return Err(e),
    }
    Ok(f)
}
async fn limited(api: &crate::lichess::Api, path: String) -> Result<Vec<Value>> {
    match api.get_ndjson(&path).await {
        Err(e) if e.to_string().contains("429") => { tokio::time::sleep(std::time::Duration::from_secs(60)).await; api.get_ndjson(&path).await }
        r => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const H: u64 = 3_600_000;
    fn clock(day: i64) -> Clock { Clock::fixed(day as u64 * 86_400_000 + 12 * H, 0) }
    fn ledger(days: &[(i64, u32)]) -> Ledger { let mut l = Ledger { version: 1, level: "regular".into(), goals: vec![(0, 30)], ..Ledger::default() }; for (d, x) in days { l.days.insert(*d, *x); } l }
    fn streak(l: &Ledger, today: i64) -> (u64, u64, u64) { let s = l.status(&clock(today)); (s["streak"].as_u64().unwrap(), s["best_streak"].as_u64().unwrap(), s["freezes"].as_u64().unwrap()) }
    #[test]
    fn streak_counts_days_and_unmet_today_is_safe() {
        let l = ledger(&[(100, 30), (101, 45), (102, 10)]);
        assert_eq!(streak(&l, 101), (2, 2, 0)); assert_eq!(streak(&l, 102), (2, 2, 0), "today below goal keeps yesterday's streak");
        assert_eq!(l.status(&clock(102))["at_risk"], true);
        assert_eq!(streak(&l, 104), (0, 2, 0), "a missed day ends it");
    }
    #[test]
    fn freeze_earned_every_seven_days_capped_and_auto_used() {
        let mut days: Vec<(i64, u32)> = (100..107).map(|d| (d, 30)).collect();
        assert_eq!(streak(&ledger(&days), 107), (7, 7, 1));
        days.extend((107..121).map(|d| (d, 30))); assert_eq!(streak(&ledger(&days), 121), (21, 21, 2), "max two held");
        let l = ledger(&days); // 121 and 122 missed: both frozen, streak kept
        let s = l.status(&clock(123)); assert_eq!((s["streak"].as_u64(), s["freezes"].as_u64()), (Some(21), Some(0)));
        assert_eq!(s["history"][27]["frozen"], true);
        assert_eq!(streak(&ledger(&days), 124).0, 0, "no freeze left: broken");
    }
    #[test]
    fn repair_with_double_goal_once_per_break() {
        let mut l = ledger(&[(100, 30), (101, 30), (102, 30)]); // day 103 missed
        let s = l.status(&clock(104)); assert_eq!((s["streak"].as_u64(), s["repair"]["need"].as_u64(), s["repair"]["restores"].as_u64()), (Some(0), Some(60), Some(4)));
        l.days.insert(104, 59); assert_eq!(l.status(&clock(104))["streak"], 1, "59 XP only meets the goal");
        l.days.insert(104, 60); let s = l.status(&clock(104)); assert_eq!((s["streak"].as_u64(), s["repair"].is_null(), s["history"][29]["repaired"].clone()), (Some(4), true, json!(true)));
        l.days.insert(105, 30); assert_eq!(streak(&l, 105).0, 5, "streak continues after a repair");
        let mut late = ledger(&[(100, 30), (101, 30)]); late.days.insert(104, 90); // two days later: no repair window
        assert_eq!(streak(&late, 104).0, 1);
    }
    #[test]
    fn local_day_boundaries_follow_the_timezone() {
        let at = 1_767_321_000_000u64; // 2026-01-02 02:30 UTC = 2026-01-01 23:30 at UTC-3
        let (utc, br) = (Clock::fixed(at, 0), Clock::fixed(at, -3 * 3600));
        assert_eq!((date_of(utc.day(at)), date_of(br.day(at))), ("2026-01-02".into(), "2026-01-01".into()));
        let mut l = ledger(&[]); l.award(&br, at, "x", 30, None); l.award(&br, at + 3 * H, "x", 30, None); // 02:30 local next day
        assert_eq!((l.days[&br.day(at)], l.days[&br.day(at + 3 * H)]), (30, 30));
        assert_eq!(br.day(at + 3 * H) - br.day(at), 1);
        assert_eq!((date_of(0), date_of(20_454)), ("1970-01-01".into(), "2026-01-01".into()));
    }
    #[test]
    fn award_dedupes_by_key_and_goal_levels_apply_from_today() {
        let c = clock(100); let mut l = Ledger::fresh(&c);
        assert_eq!(l.award(&c, c.now_ms, "game", 10, Some("game:abc".into())), 10); assert_eq!(l.award(&c, c.now_ms, "game", 10, Some("game:abc".into())), 0);
        assert_eq!(l.award(&c, c.now_ms, "guess", 2, None) + l.award(&c, c.now_ms, "guess", 2, None), 4);
        assert_eq!(l.today_xp(&c), 14);
        assert!(l.set_goal(&c, "nope").is_err()); l.set_goal(&c, "intense").unwrap();
        assert_eq!(l.status(&c)["goal"], 60); l.set_goal(&clock(101), "casual").unwrap();
        assert_eq!((l.status(&clock(101))["goal"].clone(), l.goal_on(100)), (json!(10), 60), "earlier days keep their goal");
        assert_eq!((goal_xp("casual"), goal_xp("regular"), goal_xp("intense")), (Some(10), Some(30), Some(60)));
    }
    #[test]
    fn rewards_and_sync_dedupe_with_in_app_items() {
        assert_eq!(reward(&json!({"cmd":"study_try","mode":"review"}), &json!({"correct":true})), vec![]);
        assert_eq!(reward(&json!({"cmd":"study_try"}), &json!({"correct":true})), vec![("guess", 2)]);
        assert_eq!(reward(&json!({"cmd":"lesson_finish"}), &json!({"perfect":true})), vec![("lesson", 10), ("lesson-perfect", 10)]);
        assert_eq!(reward(&json!({"cmd":"lesson_finish"}), &json!({"perfect":false})), vec![("lesson", 10)]);
        assert_eq!(reward(&json!({"cmd":"lesson_finish"}), &json!({"perfect":true,"replay":true})), vec![("lesson-replay", 2)]);
        assert_eq!(reward(&json!({"cmd":"lesson_finish"}), &json!({"perfect":false,"unit_completed":{"id":"u"}})), vec![("lesson", 10), ("unit", 25)]);
        assert_eq!(reward(&json!({"cmd":"lesson_finish"}), &json!({"review":true,"mastered":["x"]})), vec![("course-review", 5), ("mastered", 20)]);
        assert_eq!(reward(&json!({"cmd":"course_review"}), &json!({"mastered":true})), vec![("mastered", 20)]);
        assert_eq!(reward(&json!({"cmd":"course_review"}), &json!({"mastered":false})), vec![]);
        assert_eq!(reward(&json!({"cmd":"drill_move"}), &json!({"result":{"outcome":"success"}})), vec![("drill", 12)]);
        assert_eq!(reward(&json!({"cmd":"drill_move"}), &json!({"result":{"outcome":"success"},"first_win":true})), vec![("drill", 12), ("bot", 30)]);
        assert_eq!(reward(&json!({"cmd":"drill_move"}), &json!({"result":{"outcome":"success"},"first_win":true,"boss":true})), vec![("drill", 12), ("boss", 50)]);
        assert_eq!(reward(&json!({"cmd":"train_own_review"}), &json!({"correct":true,"fixed":true})), vec![("own", 4), ("fixed", 15)]);
        assert_eq!(reward(&json!({"cmd":"train_own_review"}), &json!({"correct":false,"fixed":false})), vec![]);
        assert_eq!(reward(&json!({"cmd":"train_wp_answer"}), &json!({"solved":true,"finished":{}})), vec![("puzzle", 5), ("cycle", 10)]);
        let c = clock(100); let mut l = Ledger::fresh(&c);
        let f = || Fetched { games: vec![("g1".into(), Some("rapid".into()), c.now_ms)], puzzles: vec![("p1".into(), c.now_ms)], ..Fetched::default() };
        assert_eq!(l.apply(&c, f()), 25); assert_eq!(l.apply(&c, f()), 0, "synced twice");
        let mut g = Game::local("g1".into()); g.status = "mate".into(); g.moves = vec!["e2e4".into(); 8]; g.updated_ms = c.now_ms; g.speed = Some("rapid".into());
        assert_eq!(l.scan_games(&c, &[g]), 0, "same game seen in-app after the sync");
        let mut old = Game::local("old".into()); old.status = "mate".into(); old.moves = vec!["e2e4".into(); 8]; old.updated_ms = 1;
        assert_eq!(l.scan_games(&c, &[old]), 0, "history before the ledger started is not backfilled");
    }
    #[test]
    fn reminder_fires_once_when_goal_is_open() {
        let c = Clock::fixed(100 * 86_400_000 + 20 * H, 0); let mut l = Ledger::fresh(&c);
        assert!(l.reminder_due(&c).is_none(), "off by default");
        l.set_reminder(Some(true), Some("19:00")).unwrap(); assert!(l.set_reminder(None, Some("7pm")).is_err());
        l.award(&c, c.now_ms, "x", 12, None);
        assert_eq!(l.reminder_due(&c).as_deref(), Some("Daily goal: 12/30 XP — quick session?")); assert!(l.reminder_due(&c).is_none());
        let mut early = Ledger::fresh(&c); early.set_reminder(Some(true), Some("21:00")).unwrap(); assert!(early.reminder_due(&c).is_none());
    }
}
