//! Daily and weekly quests, gems and chests. Data: `quests.json`. Cosmetics only, never real money, no penalty: an unfinished quest just expires.
//! Progress reads the XP ledger (XP per day, goal days, and how many times each XP kind was earned), so every activity that earns XP counts.
//! Rewards: daily quest 10 gems, all three dailies a common chest; weekly quest 40 gems, both weeklies a rare chest;
//! each achievement tier pays by rarity (common 10, rare 25, epic 50, legendary 100), once, also for tiers reached before the wallet existed.
//! Cosmetics (never affect training): piece sets (ui/pieces, see ATTRIBUTION.md), board themes and titles. They come from the shop
//! (4 items a day, priced by rarity), from chests (a chance of an unowned item up to the chest's rarity) or from achievements.
use crate::xp::{Clock, date_of};
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::{BTreeMap, BTreeSet}, path::Path};

/// What a quest measures: times an XP kind was earned, XP in the period (target = goal × days), or days the daily goal was met.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Measure { Kind(&'static str), Xp, GoalDays }
struct Def { id: &'static str, title: &'static str, measure: Measure, target: u32 }
const fn q(id: &'static str, title: &'static str, measure: Measure, target: u32) -> Def { Def { id, title, measure, target } }
const DAILY: &[Def] = &[
    q("d-xp", "Earn your daily goal in XP", Measure::Xp, 1),
    q("d-lessons", "Finish 2 lessons", Measure::Kind("lesson"), 2),
    q("d-puzzles", "Solve 5 puzzles", Measure::Kind("puzzle"), 5),
    q("d-review", "Review 10 cards", Measure::Kind("review"), 10),
    q("d-session", "Do a quick session", Measure::Kind("session"), 1),
    q("d-game", "Play a game", Measure::Kind("game"), 1),
    q("d-perfect", "Get full marks in a lesson", Measure::Kind("lesson-perfect"), 1),
    q("d-drills", "Play 3 drills", Measure::Kind("drill"), 3),
    q("d-guess", "Guess 10 master moves", Measure::Kind("guess"), 10),
];
const WEEKLY: &[Def] = &[
    q("w-goal", "Meet your daily goal on 5 days", Measure::GoalDays, 5),
    q("w-xp", "Earn a week of daily goals in XP", Measure::Xp, 7),
    q("w-games", "Play 5 games", Measure::Kind("game"), 5),
    q("w-puzzles", "Solve 25 puzzles", Measure::Kind("puzzle"), 25),
    q("w-lessons", "Finish 8 lessons", Measure::Kind("lesson"), 8),
];
const DAILY_GEMS: u32 = 10;
const WEEKLY_GEMS: u32 = 40;
pub fn tier_gems(rarity: &str) -> u32 { match rarity { "legendary" => 100, "epic" => 50, "rare" => 25, _ => 10 } }
fn chest_range(kind: &str) -> (u32, u32) { match kind { "epic" => (100, 250), "rare" => (40, 100), _ => (15, 40) } }
/// Chance in percent that a chest also holds a cosmetic.
fn chest_drop(kind: &str) -> u64 { match kind { "epic" => 70, "rare" => 35, _ => 15 } }
fn rank(rarity: &str) -> u8 { match rarity { "legendary" => 3, "epic" => 2, "rare" => 1, _ => 0 } }
pub fn price(rarity: &str) -> u32 { match rarity { "epic" => 350, "rare" => 150, _ => 60 } }
const SHOP_SIZE: usize = 4;

/// A cosmetic: `kind` pieces | board | title; `data` = board colours "light,dark"; `source` shop | chest | ach:<achievement id>.
pub struct Item { pub id: &'static str, kind: &'static str, name: &'static str, rarity: &'static str, source: &'static str, data: &'static str }
const fn it(id: &'static str, kind: &'static str, name: &'static str, rarity: &'static str, source: &'static str, data: &'static str) -> Item { Item { id, kind, name, rarity, source, data } }
pub const CATALOG: &[Item] = &[
    it("pieces-glyph", "pieces", "Classic glyphs", "common", "default", ""),
    it("pieces-cburnett", "pieces", "Cburnett", "common", "shop", ""),
    it("pieces-merida", "pieces", "Merida", "common", "shop", ""),
    it("pieces-chessnut", "pieces", "Chessnut", "rare", "shop", ""),
    it("pieces-mpchess", "pieces", "MPChess", "rare", "chest", ""),
    it("pieces-celtic", "pieces", "Celtic", "rare", "shop", ""),
    it("pieces-fantasy", "pieces", "Fantasy", "epic", "chest", ""),
    it("pieces-rhosgfx", "pieces", "Pixel (RhosGFX)", "epic", "shop", ""),
    it("pieces-papercut", "pieces", "Papercut", "epic", "chest", ""),
    it("board-desktop", "board", "Desktop theme", "common", "default", ""),
    it("board-walnut", "board", "Walnut", "common", "shop", "#e8c99b,#a97a50"),
    it("board-tournament", "board", "Tournament", "common", "shop", "#eeeed2,#769656"),
    it("board-ice", "board", "Ice", "common", "chest", "#dee3e6,#8ca2ad"),
    it("board-coral", "board", "Coral", "rare", "shop", "#f3d9c4,#c9756a"),
    it("board-marble", "board", "Marble", "rare", "chest", "#e9e4dc,#9a8f86"),
    it("board-zurich", "board", "Zürich 1953", "rare", "shop", "#ecdcb3,#7b6a4c"),
    it("board-midnight", "board", "Midnight", "epic", "chest", "#8a94a6,#3b4355"),
    it("title-none", "title", "No title", "common", "default", ""),
    it("title-woodpusher", "title", "Woodpusher", "common", "shop", ""),
    it("title-tactician", "title", "Tactician", "rare", "shop", ""),
    it("title-gambiteer", "title", "Gambiteer", "rare", "chest", ""),
    it("title-endgame-monk", "title", "Endgame Monk", "epic", "shop", ""),
    it("title-smother-artist", "title", "Smother Artist", "rare", "ach:mate-smothered", ""),
    it("title-giant-killer", "title", "Giant Killer", "rare", "ach:upset", ""),
    it("title-bridge-builder", "title", "Bridge Builder", "rare", "ach:lucena", ""),
    it("title-flawless", "title", "Flawless", "rare", "ach:perfect-session", ""),
    it("title-on-fire", "title", "On Fire", "rare", "ach:streak", ""),
];
fn item(id: &str) -> Option<&'static Item> { CATALOG.iter().find(|i| i.id == id) }

#[derive(Clone, Serialize, Deserialize)]
struct Quest { id: String, target: u32, base: u32, progress: u32, done: Option<u64> }
#[derive(Clone, Serialize, Deserialize, Default)]
struct Period { key: i64, quests: Vec<Quest>, chest_given: bool }
#[derive(Clone, Serialize, Deserialize)]
struct Chest { kind: String, from: String, at: u64 }
#[derive(Serialize, Deserialize, Default)]
pub struct Rewards {
    version: u32,
    gems: u32,
    earned: u32,
    chests: Vec<Chest>,
    /// "achievement:tier" already paid.
    paid: BTreeSet<String>,
    daily: Period,
    weekly: Period,
    log: Vec<Value>,
    #[serde(default)]
    owned: BTreeSet<String>,
    /// Equipped item per kind (pieces, board, title); a missing kind uses its default.
    #[serde(default)]
    equipped: BTreeMap<String, String>,
}
/// XP facts the quests read: today's XP and goal, the last 30 days (xp_status history), and the kind counters.
pub struct Facts<'a> { pub status: &'a Value, pub kinds: &'a BTreeMap<String, u32> }

/// Monday-based week number (1970-01-01 was a Thursday).
fn week(day: i64) -> i64 { (day + 3).div_euclid(7) }
/// Small deterministic generator (splitmix64) for quest picks and chest contents.
fn mix(mut x: u64) -> u64 { x = x.wrapping_add(0x9E37_79B9_7F4A_7C15); x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9); x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB); x ^ (x >> 31) }

impl Rewards {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() { return Ok(Self { version: 1, daily: Period { key: i64::MIN, ..Period::default() }, weekly: Period { key: i64::MIN, ..Period::default() }, ..Self::default() }); }
        let r: Self = serde_json::from_slice(&std::fs::read(path)?).map_err(|e| anyhow::anyhow!("Invalid quests file; kept for recovery: {e}"))?;
        if r.version != 1 { bail!("Unsupported quests version"); }
        Ok(r)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        crate::private_dir(path.parent().ok_or_else(|| anyhow::anyhow!("Missing data folder"))?)?;
        let tmp = path.with_extension("tmp"); std::fs::write(&tmp, serde_json::to_vec(self)?)?; std::fs::rename(tmp, path)?; Ok(())
    }
    fn credit(&mut self, clock: &Clock, gems: u32, why: String) {
        self.gems += gems; self.earned += gems;
        self.log.push(json!({"at": clock.now_ms, "gems": gems, "why": why})); let n = self.log.len(); if n > 50 { self.log.drain(..n - 50); }
    }
    /// Pays every achievement tier not paid yet: (`id:tier`, rarity, name). Returns the gems added.
    pub fn pay_achievements(&mut self, clock: &Clock, tiers: &[(String, &str, &str)]) -> u32 {
        let mut total = 0;
        for (key, rarity, name) in tiers { if self.paid.insert(key.clone()) { let g = tier_gems(rarity); total += g; self.credit(clock, g, format!("Achievement: {name}")); } }
        for i in CATALOG { if let Some(a) = i.source.strip_prefix("ach:") && tiers.iter().any(|t| t.0.split(':').next() == Some(a)) { self.owned.insert(i.id.into()); } }
        total
    }
    fn value(m: Measure, f: &Facts, days: std::ops::RangeInclusive<i64>, today: i64) -> u32 {
        let hist = f.status["history"].as_array().cloned().unwrap_or_default();
        // history holds the last 30 days, oldest first, ending today.
        let in_range = |i: usize| days.contains(&(today - (hist.len() - 1 - i) as i64));
        match m {
            Measure::Kind(k) => f.kinds.get(k).copied().unwrap_or(0),
            Measure::Xp => hist.iter().enumerate().filter(|(i, _)| in_range(*i)).map(|(_, h)| h["xp"].as_u64().unwrap_or(0) as u32).sum(),
            Measure::GoalDays => hist.iter().enumerate().filter(|(i, h)| in_range(*i) && h["met"] == true).count() as u32,
        }
    }
    /// Picks `n` quests of a pool for a period: the XP quests always qualify, the others only if their activity was ever used (fallback: any).
    fn pick(pool: &'static [Def], n: usize, seed: u64, kinds: &BTreeMap<String, u32>) -> Vec<&'static Def> {
        let used = |d: &Def| match d.measure { Measure::Kind(k) => kinds.get(k).is_some_and(|c| *c > 0), _ => true };
        let mut cands: Vec<&Def> = pool.iter().filter(|d| used(d)).collect();
        if cands.len() < n { cands = pool.iter().collect(); }
        let mut keyed: Vec<(u64, &Def)> = cands.into_iter().enumerate().map(|(i, d)| (mix(seed ^ (i as u64) << 32), d)).collect();
        keyed.sort_by_key(|k| k.0); keyed.into_iter().take(n).map(|k| k.1).collect()
    }
    fn start(pool: &'static [Def], n: usize, key: i64, salt: u64, f: &Facts, goal: u32) -> Period {
        let quests = Self::pick(pool, n, mix(key as u64 ^ salt), f.kinds).into_iter().map(|d| {
            let (target, base) = match d.measure { Measure::Xp => (d.target * goal, 0), Measure::GoalDays => (d.target, 0), Measure::Kind(k) => (d.target, f.kinds.get(k).copied().unwrap_or(0)) };
            Quest { id: d.id.into(), target, base, progress: 0, done: None }
        }).collect();
        Period { key, quests, chest_given: false }
    }
    /// Starts new periods, updates progress, pays finished quests and period chests. Returns notification lines.
    pub fn refresh(&mut self, clock: &Clock, f: &Facts) -> Vec<String> {
        let today = clock.today(); let goal = f.status["goal"].as_u64().unwrap_or(30) as u32;
        if self.daily.key != today { self.daily = Self::start(DAILY, 3, today, 0xD, f, goal); }
        if self.weekly.key != week(today) { self.weekly = Self::start(WEEKLY, 2, week(today), 0x7, f, goal); }
        let mut lines = vec![];
        for weekly in [false, true] {
            let (pool, days, gems, chest) = if weekly { (WEEKLY, week(today) * 7 - 3..=today, WEEKLY_GEMS, "rare") } else { (DAILY, today..=today, DAILY_GEMS, "common") };
            let mut period = std::mem::take(if weekly { &mut self.weekly } else { &mut self.daily });
            for q in &mut period.quests {
                let Some(d) = pool.iter().find(|d| d.id == q.id) else { continue };
                q.progress = Self::value(d.measure, f, days.clone(), today).saturating_sub(q.base).min(q.target);
                if q.done.is_none() && q.progress >= q.target { q.done = Some(clock.now_ms); self.credit(clock, gems, format!("Quest: {}", d.title)); lines.push(format!("✔ {} (+{gems} gems)", d.title)); }
            }
            if !period.chest_given && !period.quests.is_empty() && period.quests.iter().all(|q| q.done.is_some()) {
                period.chest_given = true; self.chests.push(Chest { kind: chest.into(), from: if weekly { "Weekly quests" } else { "Daily quests" }.into(), at: clock.now_ms });
                lines.push(format!("🎁 {} chest earned", if weekly { "Rare" } else { "Common" }));
            }
            *(if weekly { &mut self.weekly } else { &mut self.daily }) = period;
        }
        lines
    }
    /// Opens the oldest chest: its gems (random within the chest's range) and maybe an unowned shop/chest cosmetic up to its rarity.
    pub fn open_chest(&mut self, clock: &Clock) -> Result<Value> {
        if self.chests.is_empty() { bail!("No chest to open"); }
        let c = self.chests.remove(0); let (lo, hi) = chest_range(&c.kind); let r = mix(clock.now_ms ^ c.at);
        let gems = lo + (r % (hi - lo + 1) as u64) as u32;
        self.credit(clock, gems, format!("{} chest", c.kind));
        let pool: Vec<&Item> = CATALOG.iter().filter(|i| matches!(i.source, "shop" | "chest") && rank(i.rarity) <= rank(&c.kind) && !self.owned.contains(i.id)).collect();
        let drop = (mix(r) % 100 < chest_drop(&c.kind) && !pool.is_empty()).then(|| pool[(mix(r ^ 1) % pool.len() as u64) as usize]);
        if let Some(i) = drop { self.owned.insert(i.id.into()); }
        Ok(json!({"kind": c.kind, "from": c.from, "gems": gems, "balance": self.gems, "item": drop.map(|i| self.item_json(i, clock))}))
    }
    fn owns(&self, i: &Item) -> bool { i.source == "default" || self.owned.contains(i.id) }
    fn equipped_id(&self, kind: &str) -> &str {
        self.equipped.get(kind).map(String::as_str).filter(|id| item(id).is_some()).unwrap_or(match kind { "pieces" => "pieces-glyph", "board" => "board-desktop", _ => "title-none" })
    }
    /// Today's shop: SHOP_SIZE unowned shop items, the same all day.
    fn shop(&self, clock: &Clock) -> Vec<&'static Item> {
        let mut c: Vec<(u64, &Item)> = CATALOG.iter().filter(|i| i.source == "shop" && !self.owned.contains(i.id)).map(|i| (mix(clock.today() as u64 ^ i.id.bytes().fold(0, |h, b| mix(h ^ u64::from(b)))), i)).collect();
        c.sort_by_key(|x| x.0); c.into_iter().take(SHOP_SIZE).map(|x| x.1).collect()
    }
    fn item_json(&self, i: &Item, clock: &Clock) -> Value {
        let how = match i.source { "default" => "Default".to_owned(), "shop" => "Shop rotation".to_owned(), "chest" => "Chest drop only".to_owned(), s => format!("Achievement: {}", s.trim_start_matches("ach:")) };
        json!({"id": i.id, "kind": i.kind, "name": i.name, "rarity": i.rarity, "price": price(i.rarity), "owned": self.owns(i), "equipped": self.equipped_id(i.kind) == i.id,
            "in_shop": self.shop(clock).iter().any(|s| s.id == i.id), "how": how, "colors": i.data, "set": i.id.strip_prefix("pieces-").unwrap_or("")})
    }
    pub fn buy(&mut self, clock: &Clock, id: &str) -> Result<()> {
        let Some(i) = item(id) else { bail!("Unknown item") };
        if self.owns(i) { bail!("Already in your collection"); }
        if !self.shop(clock).iter().any(|s| s.id == id) { bail!("Not in today's shop"); }
        let cost = price(i.rarity); if self.gems < cost { bail!("Needs {cost} gems; you have {}", self.gems); }
        self.gems -= cost; self.owned.insert(id.into());
        self.log.push(json!({"at": clock.now_ms, "gems": -(cost as i64), "why": format!("Bought {}", i.name)})); Ok(())
    }
    pub fn equip(&mut self, id: &str) -> Result<()> {
        let Some(i) = item(id) else { bail!("Unknown item") };
        if !self.owns(i) { bail!("Not in your collection yet"); }
        self.equipped.insert(i.kind.into(), id.into()); Ok(())
    }
    /// What the boards and headers draw: piece set folder ("" = glyphs), board colours ([] = desktop theme), title.
    pub fn equipped(&self) -> Value {
        let (p, b, t) = (item(self.equipped_id("pieces")), item(self.equipped_id("board")), item(self.equipped_id("title")));
        json!({"pieces": p.and_then(|i| i.id.strip_prefix("pieces-")).filter(|s| *s != "glyph").unwrap_or(""),
            "board": b.map(|i| i.data.split(',').filter(|c| !c.is_empty()).collect::<Vec<_>>()).unwrap_or_default(),
            "title": t.filter(|i| i.id != "title-none").map_or("", |i| i.name)})
    }
    pub fn status(&self, clock: &Clock) -> Value {
        let today = clock.today();
        let list = |p: &Period, pool: &[Def], ends: i64| -> Value {
            json!({"ends": date_of(ends), "chest_given": p.chest_given, "quests": p.quests.iter().map(|q| {
                let title = pool.iter().find(|d| d.id == q.id).map_or(q.id.as_str(), |d| d.title);
                json!({"id": q.id, "title": title, "progress": q.progress, "target": q.target, "done": q.done.is_some()})
            }).collect::<Vec<_>>()})
        };
        json!({"gems": self.gems, "earned": self.earned, "chests": self.chests.iter().map(|c| json!({"kind": c.kind, "from": c.from})).collect::<Vec<_>>(),
            "daily": list(&self.daily, DAILY, today), "weekly": list(&self.weekly, WEEKLY, week(today) * 7 + 3), "log": self.log.iter().rev().take(10).collect::<Vec<_>>(),
            "rewards": {"daily": DAILY_GEMS, "weekly": WEEKLY_GEMS}, "equipped": self.equipped(),
            "items": CATALOG.iter().map(|i| self.item_json(i, clock)).collect::<Vec<_>>(), "shop": self.shop(clock).iter().map(|i| i.id).collect::<Vec<_>>()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DAY: u64 = 86_400_000;
    fn clock(day: i64) -> Clock { Clock::fixed(day as u64 * DAY + 12 * 3_600_000, 0) }
    fn status(today_xp: u32, met_days: usize) -> Value {
        let history: Vec<Value> = (0..30).map(|i| json!({"xp": if i == 29 { today_xp } else { 0 }, "met": i >= 30 - met_days})).collect();
        json!({"goal": 30, "history": history})
    }
    fn fresh() -> Rewards { Rewards::load(Path::new("/nonexistent")).unwrap() }
    #[test]
    fn daily_quests_use_known_activities_and_pay_once() {
        let mut r = fresh(); let kinds: BTreeMap<String, u32> = [("puzzle".to_owned(), 40), ("game".to_owned(), 3)].into();
        let s = status(0, 0); r.refresh(&clock(20_000), &Facts { status: &s, kinds: &kinds });
        let ids: BTreeSet<String> = r.daily.quests.iter().map(|q| q.id.clone()).collect();
        assert_eq!(ids, ["d-xp", "d-puzzles", "d-game"].map(String::from).into(), "only XP and the activities used so far");
        assert!(r.daily.quests.iter().all(|q| q.progress == 0), "counts start at the snapshot");
        let kinds2: BTreeMap<String, u32> = [("puzzle".to_owned(), 45), ("game".to_owned(), 4)].into();
        let s = status(30, 1); let lines = r.refresh(&clock(20_000), &Facts { status: &s, kinds: &kinds2 });
        assert_eq!(lines.len(), 4, "three quests and the chest: {lines:?}");
        assert_eq!((r.gems, r.chests.len()), (30, 1));
        assert!(r.refresh(&clock(20_000), &Facts { status: &s, kinds: &kinds2 }).is_empty(), "paid once");
        r.refresh(&clock(20_001), &Facts { status: &status(0, 1), kinds: &kinds2 });
        assert!(r.daily.quests.iter().all(|q| q.done.is_none()), "a new day brings new quests");
    }
    #[test]
    fn same_day_same_quests_and_weekly_goal_days() {
        let kinds: BTreeMap<String, u32> = DAILY.iter().filter_map(|d| match d.measure { Measure::Kind(k) => Some((k.to_owned(), 1)), _ => None }).collect();
        let (mut a, mut b) = (fresh(), fresh()); let s = status(0, 0);
        a.refresh(&clock(20_000), &Facts { status: &s, kinds: &kinds }); b.refresh(&clock(20_000), &Facts { status: &s, kinds: &kinds });
        assert_eq!(a.daily.quests.iter().map(|q| &q.id).collect::<Vec<_>>(), b.daily.quests.iter().map(|q| &q.id).collect::<Vec<_>>());
        let monday = (0..7).map(|d| 20_000 + d).find(|d| week(*d) != week(d - 1)).unwrap();
        let mut w = fresh(); w.refresh(&clock(monday + 4), &Facts { status: &status(0, 0), kinds: &kinds });
        w.weekly.quests = vec![Quest { id: "w-goal".into(), target: 5, base: 0, progress: 0, done: None }];
        w.refresh(&clock(monday + 4), &Facts { status: &status(0, 9), kinds: &kinds });
        assert_eq!(w.weekly.quests[0].progress, 5, "nine met days but only five fall in this week");
        assert_eq!(w.chests.last().map(|c| c.kind.as_str()), Some("rare"));
    }
    #[test]
    fn achievements_pay_by_rarity_once_and_chests_open_in_range() {
        let mut r = fresh(); let c = clock(20_000);
        let tiers = vec![("wins:0".to_owned(), "common", "Victories"), ("ep-mate:0".to_owned(), "legendary", "Holy hell")];
        assert_eq!(r.pay_achievements(&c, &tiers), 110); assert_eq!(r.pay_achievements(&c, &tiers), 0);
        assert!(r.open_chest(&c).is_err());
        for (i, kind) in ["common", "rare", "epic"].iter().enumerate() {
            r.chests.push(Chest { kind: (*kind).into(), from: "test".into(), at: i as u64 });
            let g = r.open_chest(&Clock::fixed(c.now_ms + i as u64, 0)).unwrap()["gems"].as_u64().unwrap() as u32;
            let (lo, hi) = chest_range(kind); assert!((lo..=hi).contains(&g), "{kind}: {g}");
        }
        assert_eq!(r.status(&c)["chests"].as_array().unwrap().len(), 0);
    }
    #[test]
    fn shop_buy_equip_and_achievement_titles() {
        let mut r = fresh(); let c = clock(20_000);
        assert_eq!(r.equipped(), json!({"pieces": "", "board": [], "title": ""}), "defaults: glyphs, desktop colours, no title");
        let shop = r.shop(&c); assert_eq!(shop.len(), SHOP_SIZE); assert!(shop.iter().all(|i| i.source == "shop"));
        assert_eq!(r.shop(&c).iter().map(|i| i.id).collect::<Vec<_>>(), shop.iter().map(|i| i.id).collect::<Vec<_>>(), "same all day");
        let first = shop[0];
        assert!(r.buy(&c, first.id).unwrap_err().to_string().starts_with("Needs"));
        r.gems = 1000; r.buy(&c, first.id).unwrap(); assert_eq!(r.gems, 1000 - price(first.rarity));
        assert!(r.buy(&c, first.id).is_err(), "owned"); assert!(!r.shop(&c).iter().any(|i| i.id == first.id), "leaves the shop");
        assert!(r.buy(&c, "pieces-fantasy").is_err(), "chest-only item is never sold");
        r.equip(first.id).unwrap(); assert!(r.equip("pieces-fantasy").is_err());
        r.owned.insert("pieces-cburnett".into()); r.equip("pieces-cburnett").unwrap(); r.owned.insert("board-zurich".into()); r.equip("board-zurich").unwrap();
        assert_eq!((r.equipped()["pieces"].clone(), r.equipped()["board"].clone()), (json!("cburnett"), json!(["#ecdcb3", "#7b6a4c"])));
        r.pay_achievements(&c, &[("mate-smothered:0".into(), "rare", "Smothered")]); r.equip("title-smother-artist").unwrap();
        assert_eq!(r.equipped()["title"], "Smother Artist");
    }
    #[test]
    fn chest_drops_stay_within_rarity_and_never_repeat() {
        let mut r = fresh(); let mut got = BTreeSet::new();
        for n in 0..400u64 {
            r.chests.push(Chest { kind: "common".into(), from: "t".into(), at: n });
            if let Some(id) = r.open_chest(&Clock::fixed(n * 7919, 0)).unwrap()["item"]["id"].as_str() { assert!(got.insert(id.to_owned()), "repeat {id}"); assert_eq!(item(id).unwrap().rarity, "common"); }
        }
        let commons = CATALOG.iter().filter(|i| matches!(i.source, "shop" | "chest") && i.rarity == "common").count();
        assert_eq!(got.len(), commons, "400 common chests eventually drop every common item, once");
    }
}
