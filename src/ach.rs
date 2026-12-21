//! Achievements and trophy case. Data: `achievements.json`. Counters come from three places:
//!   real Lichess games (synced with moves, whole history, `scan_game`): wins, short wins, mate patterns of the album, underpromotion, en-passant mate;
//!   Lichess ratings (peak of the rating history; a provisional rating or under MIN_RATED_GAMES games does not count);
//!   the XP ledger (best streak, total XP, and how many times each XP kind was earned: perfect lessons, units, mastered concepts…).
//! Each achievement has ascending tiers (bronze, silver, gold, …); reaching a tier records its time once and is never taken back.
use crate::xp::Clock;
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use shakmaty::{Bitboard, Chess, Color, Position, Role, Square, attacks, san::SanPlus};
use std::{collections::{BTreeMap, BTreeSet}, path::Path};

pub struct Def { pub id: &'static str, name: &'static str, desc: &'static str, group: &'static str, rarity: &'static str, secret: bool, counter: &'static str, tiers: &'static [u32] }
const fn d(id: &'static str, name: &'static str, desc: &'static str, group: &'static str, rarity: &'static str, counter: &'static str, tiers: &'static [u32]) -> Def { Def { id, name, desc, group, rarity, secret: false, counter, tiers } }
const RATING: &[u32] = &[1000, 1200, 1400, 1600, 1800, 2000, 2200];
pub const MEDALS: [&str; 7] = ["bronze", "silver", "gold", "platinum", "diamond", "master", "legend"];
pub const DEFS: &[Def] = &[
    d("wins", "Victories", "Win rated or casual games on Lichess", "games", "common", "wins", &[1, 10, 50, 100, 500]),
    d("short-win", "Short and sharp", "Win a game in under 20 moves", "games", "common", "short-win", &[1, 10, 50]),
    d("mate-backrank", "Back rank", "Mate with a rook or queen on the last rank, the king boxed in by its own pieces", "mates", "common", "mate-backrank", &[1, 10, 50]),
    d("mate-smothered", "Smothered", "Mate with a knight against a king surrounded by its own pieces", "mates", "rare", "mate-smothered", &[1, 5, 25]),
    d("mate-arabian", "Arabian", "Rook next to the cornered king, protected by a knight", "mates", "rare", "mate-arabian", &[1, 5, 25]),
    d("mate-opera", "Opera", "Rook mate on the king's last rank, protected by a bishop", "mates", "rare", "mate-opera", &[1, 5, 25]),
    d("mate-anastasia", "Anastasia", "Rook or queen mates on the edge file while a knight cuts the escape", "mates", "epic", "mate-anastasia", &[1, 5, 25]),
    d("mate-boden", "Boden", "Two bishops on crossing diagonals mate a blocked king", "mates", "epic", "mate-boden", &[1, 5, 25]),
    d("album", "Mate collector", "Deliver different mate patterns of the album", "mates", "epic", "album", &[2, 4, 6]),
    d("underpromotion", "Not a queen", "Promote to a knight, bishop or rook in a real game", "games", "rare", "underpromotion", &[1, 5, 20]),
    Def { secret: true, ..d("ep-mate", "Holy hell", "Mate with an en-passant capture", "games", "legendary", "ep-mate", &[1]) },
    d("rating-bullet", "Bullet rating", "Peak Lichess bullet rating", "rating", "common", "rating-bullet", RATING),
    d("rating-blitz", "Blitz rating", "Peak Lichess blitz rating", "rating", "common", "rating-blitz", RATING),
    d("rating-rapid", "Rapid rating", "Peak Lichess rapid rating", "rating", "common", "rating-rapid", RATING),
    d("rating-classical", "Classical rating", "Peak Lichess classical rating", "rating", "common", "rating-classical", RATING),
    d("streak", "On fire", "Best daily-goal streak", "training", "common", "streak", &[7, 30, 100, 365]),
    d("xp", "Experience", "Total XP earned", "training", "common", "xp", &[1000, 5000, 20000, 50000]),
    d("perfect-session", "Flawless", "Perfect quick sessions", "training", "rare", "xp:perfect", &[1, 10, 50]),
    d("perfect-lesson", "Top marks", "Lessons finished with full credit on every step", "course", "common", "xp:lesson-perfect", &[1, 10, 50]),
    d("units", "Unit by unit", "Course units completed", "course", "common", "xp:unit", &[1, 10, 30]),
    d("mastered", "Mastery", "Concepts taken to mastery level 5", "course", "rare", "xp:mastered", &[1, 10, 50]),
    d("woodpecker", "Woodpecker", "Woodpecker cycles finished", "training", "rare", "xp:cycle", &[1, 5, 20]),
];
const MATES: [&str; 6] = ["mate-backrank", "mate-smothered", "mate-arabian", "mate-opera", "mate-anastasia", "mate-boden"];
const PERFS: [&str; 4] = ["bullet", "blitz", "rapid", "classical"];

// ---- Detectors -------------------------------------------------------------------------------------------------------------------------------
/// Album patterns in a checkmate position (the side to move is mated). Several can match one mate.
pub fn mate_patterns(pos: &Chess) -> Vec<&'static str> {
    let (b, loser) = (pos.board(), pos.turn()); let winner = !loser;
    let (Some(k), true) = (b.king_of(loser), pos.is_checkmate()) else { return vec![] };
    let checkers = pos.checkers(); if checkers.count() != 1 { return vec![] }
    let Some(c) = checkers.first() else { return vec![] }; let role = b.role_at(c);
    let around = attacks::king_attacks(k);
    let own = |sq: Square| b.color_at(sq) == Some(loser);
    let defended_by = |sq: Square, r: Role| (b.attacks_to(sq, winner, b.occupied()) & b.by_piece(r.of(winner))).any();
    let back = k.rank() == loser.backrank();
    let edge_file = |sq: Square| matches!(sq.file(), shakmaty::File::A | shakmaty::File::H);
    let mut out = vec![];
    if role == Some(Role::Knight) && around.into_iter().all(own) { out.push("mate-smothered"); }
    if back && matches!(role, Some(Role::Rook | Role::Queen)) && c.rank() == k.rank() && around.into_iter().filter(|s| s.rank() != k.rank()).all(own) { out.push("mate-backrank"); }
    if back && edge_file(k) && role == Some(Role::Rook) && c.distance(k) == 1 && (c.file() == k.file() || c.rank() == k.rank()) && defended_by(c, Role::Knight) { out.push("mate-arabian"); }
    if back && role == Some(Role::Rook) && defended_by(c, Role::Bishop) { out.push("mate-opera"); }
    if edge_file(k) && matches!(role, Some(Role::Rook | Role::Queen)) && c.file() == k.file() {
        let inner: Vec<Square> = around.into_iter().filter(|s| s.file() != k.file()).collect();
        let knights = b.by_piece(Role::Knight.of(winner));
        let cut = inner.iter().filter(|s| (attacks::knight_attacks(**s) & knights).any()).count();
        if cut >= 2 && inner.iter().any(|s| own(*s)) { out.push("mate-anastasia"); }
    }
    if role == Some(Role::Bishop) {
        let occ = b.occupied() ^ Bitboard::from(k);
        let other = b.by_piece(Role::Bishop.of(winner)) ^ Bitboard::from(c);
        let covers = other.into_iter().any(|o| (attacks::bishop_attacks(o, occ) & around).any() && o.is_light() != c.is_light());
        if covers && around.into_iter().any(own) { out.push("mate-boden"); }
    }
    out
}

/// Counter keys a finished Lichess game (export JSON with SAN `moves`) adds for `user`. Standard chess only.
pub fn scan_game(g: &Value, user: &str) -> Vec<&'static str> {
    if g["variant"].as_str().unwrap_or("standard") != "standard" { return vec![] }
    let me = if g["players"]["white"]["user"]["id"].as_str().is_some_and(|u| u.eq_ignore_ascii_case(user)) { Color::White }
        else if g["players"]["black"]["user"]["id"].as_str().is_some_and(|u| u.eq_ignore_ascii_case(user)) { Color::Black } else { return vec![] };
    let won = g["winner"].as_str() == Some(if me == Color::White { "white" } else { "black" });
    let mut pos = Chess::default(); let mut out = vec![]; let mut last_ep = false; let mut plies = 0;
    for san in g["moves"].as_str().unwrap_or("").split_whitespace() {
        let Some(m) = san.parse::<SanPlus>().ok().and_then(|s| s.san.to_move(&pos).ok()) else { return vec![] };
        let mine = pos.turn() == me;
        if mine && m.promotion().is_some_and(|r| r != Role::Queen) && !out.contains(&"underpromotion") { out.push("underpromotion"); }
        last_ep = mine && m.is_en_passant(); pos.play_unchecked(m); plies += 1;
    }
    if !won { return out; }
    out.push("wins");
    if plies < 40 { out.push("short-win"); }
    if g["status"] == "mate" && pos.is_checkmate() { out.extend(mate_patterns(&pos)); if last_ep { out.push("ep-mate"); } }
    out
}

// ---- Book --------------------------------------------------------------------------------------------------------------------------------
#[derive(Serialize, Deserialize, Default)]
pub struct Book {
    version: u32,
    counts: BTreeMap<String, u32>,
    /// Unlock time (ms) of each tier reached, per achievement.
    unlocked: BTreeMap<String, Vec<u64>>,
    /// "id:tier" already shown in the trophy case.
    viewed: BTreeSet<String>,
    games: BTreeSet<String>,
    games_sync: u64,
    last_sync: u64,
    sync_status: String,
}
/// Lichess data fetched outside the lock.
#[derive(Default)]
pub struct Fetched { games: Vec<(String, Vec<&'static str>)>, next: Option<u64>, peaks: BTreeMap<String, u32> }

impl Book {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() { return Ok(Self { version: 1, ..Self::default() }); }
        let b: Self = serde_json::from_slice(&std::fs::read(path)?).map_err(|e| anyhow::anyhow!("Invalid achievements file; kept for recovery: {e}"))?;
        if b.version != 1 { bail!("Unsupported achievements version"); }
        Ok(b)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        crate::private_dir(path.parent().ok_or_else(|| anyhow::anyhow!("Missing data folder"))?)?;
        let tmp = path.with_extension("tmp"); std::fs::write(&tmp, serde_json::to_vec(self)?)?; std::fs::rename(tmp, path)?; Ok(())
    }
    fn at_least(&mut self, key: &str, v: u32) { let c = self.counts.entry(key.into()).or_default(); *c = (*c).max(v); }
    /// XP ledger facts: `status` from xp_status, `kinds` = times each XP kind was earned.
    pub fn absorb_xp(&mut self, status: &Value, kinds: &BTreeMap<String, u32>) {
        self.at_least("streak", status["best_streak"].as_u64().unwrap_or(0) as u32);
        self.at_least("xp", status["total"].as_u64().unwrap_or(0) as u32);
        for (k, n) in kinds { self.at_least(&format!("xp:{k}"), *n); }
    }
    pub fn apply(&mut self, clock: &Clock, f: Fetched) {
        for (id, keys) in f.games { if self.games.insert(id) { for k in keys { *self.counts.entry(k.into()).or_default() += 1; } } }
        for (k, v) in f.peaks { self.at_least(&k, v); }
        if let Some(n) = f.next { self.games_sync = n; }
        self.last_sync = clock.now_ms; self.sync_status = "ok".into();
    }
    pub fn sync_failed(&mut self, clock: &Clock, why: &str) { self.last_sync = clock.now_ms; self.sync_status = why.into(); }
    pub fn sync_pointer(&self) -> u64 { self.games_sync }
    fn value(&self, def: &Def) -> u32 {
        if def.counter == "album" { return MATES.iter().filter(|m| self.counts.get(**m).is_some_and(|n| *n > 0)).count() as u32; }
        self.counts.get(def.counter).copied().unwrap_or(0)
    }
    /// Records newly reached tiers; returns (name, medal) of each.
    pub fn check(&mut self, clock: &Clock) -> Vec<(String, &'static str)> {
        let mut fresh = vec![];
        for def in DEFS {
            let reached = def.tiers.iter().take_while(|t| self.value(def) >= **t).count();
            let times = self.unlocked.entry(def.id.into()).or_default();
            while times.len() < reached { fresh.push((def.name.to_owned(), MEDALS[times.len().min(MEDALS.len() - 1)])); times.push(clock.now_ms); }
        }
        fresh
    }
    pub fn mark_viewed(&mut self) { for (id, t) in &self.unlocked { for i in 0..t.len() { self.viewed.insert(format!("{id}:{i}")); } } }
    pub fn status(&self) -> Value {
        let items: Vec<Value> = DEFS.iter().map(|def| {
            let times = self.unlocked.get(def.id).cloned().unwrap_or_default(); let tier = times.len();
            let hidden = def.secret && tier == 0;
            let new = (0..tier).any(|i| !self.viewed.contains(&format!("{}:{i}", def.id)));
            json!({"id": def.id, "name": if hidden { "???" } else { def.name }, "desc": if hidden { "Secret achievement" } else { def.desc },
                "group": def.group, "rarity": def.rarity, "secret": def.secret, "hidden": hidden, "value": self.value(def), "tiers": def.tiers,
                "tier": tier, "medal": if tier > 0 { MEDALS[(tier - 1).min(MEDALS.len() - 1)] } else { "" }, "next": def.tiers.get(tier), "unlocked": times, "new": new})
        }).collect();
        let earned: usize = self.unlocked.values().map(Vec::len).sum(); let total: usize = DEFS.iter().map(|d| d.tiers.len()).sum();
        json!({"items": items, "earned": earned, "total": total, "games": self.games.len(), "lichess": {"status": self.sync_status, "last_sync": self.last_sync}})
    }
}
/// Notification text for newly unlocked tiers; one summary line when a sync unlocks many at once.
pub fn announce(fresh: &[(String, &str)]) -> Option<String> {
    match fresh.len() { 0 => None, 1..=3 => Some(fresh.iter().map(|(n, m)| format!("🏆 {n} — {m}")).collect::<Vec<_>>().join("\n")), n => Some(format!("🏆 {n} achievements unlocked — open the trophy case (h)")) }
}

/// Lichess games since `since` (oldest first, up to 500 per call; the whole history fills in over several syncs) and rating peaks.
pub async fn fetch(api: &crate::lichess::Api, user: &str, since: u64) -> Result<Fetched> {
    let mut f = Fetched::default(); let mut from = since; let mut oldest_open: Option<u64> = None; let mut newest = None;
    for page in 0..5 {
        if page > 0 { tokio::time::sleep(std::time::Duration::from_secs(2)).await; }
        let items = api.get_ndjson(&format!("/api/games/user/{user}?since={from}&max=100&sort=dateAsc&moves=true&tags=false&clocks=false&evals=false&opening=false")).await?;
        for g in &items {
            let (Some(id), Some(created)) = (g["id"].as_str(), g["createdAt"].as_u64()) else { continue };
            newest = Some(newest.unwrap_or(0).max(created));
            match g["status"].as_str().unwrap_or("") {
                "created" | "started" => oldest_open = Some(oldest_open.map_or(created, |o: u64| o.min(created))),
                "aborted" | "noStart" => {}
                _ => f.games.push((id.into(), scan_game(g, user))),
            }
        }
        if items.len() < 100 { break; }
        from = newest.unwrap_or(from) + 1;
    }
    f.next = oldest_open.or(newest.map(|n| n + 1));
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    let (history, account) = (api.get(&format!("/api/user/{user}/rating-history")).await?, api.get("/api/account").await?);
    f.peaks = peaks(&history, &account["perfs"]);
    Ok(f)
}
/// Highest rating ever reached per speed, for speeds whose current rating is established.
pub fn peaks(history: &Value, perfs: &Value) -> BTreeMap<String, u32> {
    PERFS.iter().filter(|p| perfs[**p]["games"].as_u64().unwrap_or(0) >= crate::reference::MIN_RATED_GAMES && !perfs[**p]["prov"].as_bool().unwrap_or(false))
        .filter_map(|p| {
            let points = history.as_array()?.iter().find(|h| h["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(p)))?["points"].as_array()?;
            Some((format!("rating-{p}"), points.iter().filter_map(|x| x[3].as_u64()).max()? as u32))
        }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use shakmaty::{CastlingMode, fen::Fen};
    fn after(fen: &str, line: &[&str]) -> Chess {
        let mut p: Chess = fen.parse::<Fen>().unwrap().into_position(CastlingMode::Standard).unwrap();
        for s in line { let m = s.parse::<SanPlus>().unwrap().san.to_move(&p).unwrap(); p.play_unchecked(m); }
        p
    }
    #[test]
    fn detectors_match_the_course_album_examples() {
        let course: Value = serde_json::from_str(include_str!("../content/courses/xadrez/concepts.json")).unwrap();
        let ours = [("mate-do-corredor", "mate-backrank"), ("mate-sufocado", "mate-smothered"), ("mate-arabe", "mate-arabian"), ("mate-da-opera", "mate-opera"), ("mate-de-anastasia", "mate-anastasia"), ("mate-de-boden", "mate-boden")];
        let mut seen = 0;
        for c in course.as_array().unwrap().iter().filter(|c| c["area"] == "mate") {
            let mine = ours.iter().find(|o| c["id"] == o.0).map(|o| o.1);
            for ex in c["examples"].as_array().unwrap() {
                let line: Vec<&str> = ex["solution"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect();
                let pos = after(ex["fen"].as_str().unwrap(), &line); assert!(pos.is_checkmate(), "{} ends in mate", c["id"]);
                let got = mate_patterns(&pos);
                if let Some(m) = mine { assert!(got.contains(&m), "{} example {} -> {got:?}", c["id"], ex["fen"]); seen += 1; }
            }
        }
        assert_eq!(seen, 12, "two examples per detected pattern");
    }
    #[test]
    fn detectors_reject_plain_mates() {
        assert_eq!(mate_patterns(&after("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", &["f3", "e5", "g4", "Qh4#"])), Vec::<&str>::new(), "fool's mate");
        assert_eq!(mate_patterns(&after("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", &["e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6", "Qxf7#"])), Vec::<&str>::new(), "scholar's mate");
        assert_eq!(mate_patterns(&after("6k1/8/6K1/8/8/8/8/R7 w - - 0 1", &["Ra8#"])), Vec::<&str>::new(), "king and rook mate: the king boxes, not own pieces");
    }
    fn game(moves: &str, white: &str, winner: &str, status: &str) -> Value {
        json!({"id": "g", "variant": "standard", "status": status, "winner": winner, "moves": moves,
            "players": {"white": {"user": {"id": white}}, "black": {"user": {"id": "rival"}}}})
    }
    #[test]
    fn games_count_wins_short_wins_patterns_and_underpromotion() {
        let smothered = "e4 c6 d4 d5 Nc3 dxe4 Nxe4 Nd7 Qe2 Ngf6 Nd6#";
        assert_eq!(scan_game(&game(smothered, "me", "white", "mate"), "Me"), vec!["wins", "short-win", "mate-smothered"]);
        assert_eq!(scan_game(&game(smothered, "rival2", "white", "mate"), "me"), Vec::<&str>::new(), "not my game");
        assert_eq!(scan_game(&json!({"variant": "chess960", "moves": smothered}), "me"), Vec::<&str>::new());
        assert_eq!(scan_game(&game("e4 e5", "me", "black", "resign"), "me"), Vec::<&str>::new(), "a loss adds nothing");
        // White underpromotes (bxa8=N), then wins on time.
        let promo = "e4 d5 exd5 c6 dxc6 Qb6 cxb7 Qxb2 bxa8=N";
        assert_eq!(scan_game(&game(promo, "me", "white", "outoftime"), "me"), vec!["underpromotion", "wins", "short-win"]);
    }
    #[test]
    fn tiers_unlock_once_and_album_counts_distinct_patterns() {
        let c = Clock::fixed(1_000, 0); let mut b = Book::load(Path::new("/nonexistent")).unwrap();
        let f = |ids: &[&str], keys: Vec<&'static str>| Fetched { games: ids.iter().map(|i| (i.to_string(), keys.clone())).collect(), ..Fetched::default() };
        b.apply(&c, f(&["a"], vec!["wins", "mate-smothered"]));
        let first = b.check(&c); assert_eq!(first, vec![("Victories".into(), "bronze"), ("Smothered".into(), "bronze")]);
        b.apply(&c, f(&["a"], vec!["wins", "mate-smothered"])); assert_eq!(b.counts["wins"], 1, "same game synced twice");
        b.apply(&c, f(&["b"], vec!["wins", "mate-backrank"]));
        assert_eq!(b.check(&c), vec![("Back rank".into(), "bronze"), ("Mate collector".into(), "bronze")]);
        assert!(b.check(&c).is_empty(), "nothing new");
        let s = b.status(); let album = s["items"].as_array().unwrap().iter().find(|i| i["id"] == "album").unwrap();
        assert_eq!((album["value"].as_u64(), album["next"].as_u64(), album["new"].as_bool()), (Some(2), Some(4), Some(true)));
        let secret = s["items"].as_array().unwrap().iter().find(|i| i["id"] == "ep-mate").unwrap(); assert_eq!(secret["name"], "???");
        b.mark_viewed(); assert!(b.status()["items"].as_array().unwrap().iter().all(|i| i["new"] == false));
    }
    #[test]
    fn xp_facts_and_rating_peaks_feed_counters() {
        let c = Clock::fixed(1_000, 0); let mut b = Book::load(Path::new("/nonexistent")).unwrap();
        b.absorb_xp(&json!({"best_streak": 8, "total": 1200}), &BTreeMap::from([("lesson-perfect".into(), 1), ("unit".into(), 0)]));
        let names: Vec<String> = b.check(&c).into_iter().map(|f| f.0).collect();
        assert_eq!(names, vec!["On fire", "Experience", "Top marks"]);
        b.absorb_xp(&json!({"best_streak": 3, "total": 1300}), &BTreeMap::new()); assert_eq!(b.counts["streak"], 8, "counters never go down");
        let history = json!([{"name": "Rapid", "points": [[2026, 0, 1, 980], [2026, 1, 1, 1230], [2026, 2, 1, 1100]]}, {"name": "Blitz", "points": [[2026, 0, 1, 1500]]}]);
        let perfs = json!({"rapid": {"games": 40, "prov": false}, "blitz": {"games": 8, "prov": true}});
        assert_eq!(peaks(&history, &perfs), BTreeMap::from([("rating-rapid".into(), 1230)]), "provisional blitz ignored");
        let mut b = Book::load(Path::new("/nonexistent")).unwrap(); b.apply(&c, Fetched { peaks: peaks(&history, &perfs), ..Fetched::default() });
        assert_eq!(b.check(&c), vec![("Rapid rating".into(), "bronze"), ("Rapid rating".into(), "silver")]);
        assert_eq!(announce(&[("A".into(), "gold")]).as_deref(), Some("🏆 A — gold"));
        assert_eq!(announce(&vec![("A".into(), "gold"); 5]).as_deref(), Some("🏆 5 achievements unlocked — open the trophy case (h)"));
    }
}
