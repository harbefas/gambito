//! Achievements and trophy case. Data: `achievements.json`. Counters come from three places:
//!   real Lichess games (synced with moves, whole history, `scan_game`): wins, short wins, upsets, mate patterns of the album, underpromotion,
//!   rook endings (Lucena/Philidor by material), repertoire wins, secret mates; won games are also evaluated (Lichess analysis when the game has it,
//!   else local Stockfish in the background, `analyse`) for comebacks and blunder-free wins;
//!   Lichess ratings (peak of the rating history; a provisional rating or under MIN_RATED_GAMES games does not count);
//!   the XP ledger (best streak, total XP, and how many times each XP kind was earned: perfect lessons, units, mastered concepts…).
//! Each achievement has ascending tiers (bronze, silver, gold, …); reaching a tier records its time once and is never taken back.
use crate::xp::Clock;
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use shakmaty::{Bitboard, Chess, Color, Position, Role, Square, attacks, san::SanPlus};
use std::{collections::{BTreeMap, BTreeSet}, path::Path};

/// Bump when game detectors change: the game history is scanned again (tiers already reached stay).
const SCAN_VERSION: u32 = 3;
const ENGINE_DEPTH: u64 = 10;
/// Games evaluated with local Stockfish per sync run.
const ENGINE_BATCH: usize = 20;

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
    d("upset", "Giant killer", "Win a rated game against someone rated 200+ above you", "games", "rare", "upset", &[1, 5, 20]),
    d("comeback", "Comeback", "Win a game after being -3 or worse (engine)", "games", "rare", "comeback", &[1, 5, 20]),
    d("clean-win", "Clean sheet", "Win a game of 20+ moves without a blunder (engine)", "games", "epic", "clean-win", &[1, 5, 20]),
    d("repertoire", "Prepared", "Win a game that followed your repertoire for at least 3 moves", "games", "common", "repertoire", &[5, 25, 100]),
    d("lucena", "Building a bridge", "Win a rook ending with the extra pawn (rook and pawn vs rook)", "endgames", "rare", "lucena", &[1, 5]),
    d("philidor", "Philidor holds", "Draw or win a rook vs rook-and-pawn ending as the defender", "endgames", "rare", "philidor", &[1, 5]),
    d("underpromotion", "Not a queen", "Promote to a knight, bishop or rook in a real game", "games", "rare", "underpromotion", &[1, 5, 20]),
    Def { secret: true, ..d("ep-mate", "Holy hell", "Mate with an en-passant capture", "games", "legendary", "ep-mate", &[1]) },
    Def { secret: true, ..d("castle-mate", "Castle and mate", "Deliver mate by castling", "games", "legendary", "castle-mate", &[1]) },
    Def { secret: true, ..d("pawn-mate", "Pawn power", "Deliver mate with a pawn move", "games", "epic", "pawn-mate", &[1]) },
    Def { secret: true, ..d("queenless-mate", "Who needs a queen?", "Mate while you have no queen and the opponent still has one", "games", "epic", "queenless-mate", &[1]) },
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
    d("bots", "Ladder climber", "Named bots beaten for the first time", "course", "rare", "xp:bot", &[1, 4, 9]),
    d("bosses", "Boss slayer", "Stage bosses and famous-game bosses beaten", "course", "epic", "xp:boss", &[1, 4, 10]),
    d("fixed", "Learned from it", "Tactics you missed in your own games, then found three times in a row", "training", "rare", "xp:fixed", &[1, 10, 50]),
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

/// Side with the single pawn in a king-rook(-pawn) vs king-rook ending, if `pos` is one.
fn rook_ending(pos: &Chess) -> Option<Color> {
    let b = pos.board(); let count = |r: Role, c: Color| b.by_piece(r.of(c)).count();
    if [Role::Knight, Role::Bishop, Role::Queen].iter().any(|r| count(*r, Color::White) + count(*r, Color::Black) > 0) { return None; }
    if count(Role::Rook, Color::White) != 1 || count(Role::Rook, Color::Black) != 1 { return None; }
    match (count(Role::Pawn, Color::White), count(Role::Pawn, Color::Black)) { (1, 0) => Some(Color::White), (0, 1) => Some(Color::Black), _ => None }
}
/// A finished game still to be evaluated by local Stockfish (no Lichess analysis): engine detectors when won, mistakes either way.
#[derive(Clone, Serialize, Deserialize)]
pub struct Pending { pub id: String, moves: String, white: bool, #[serde(default)] won: bool, #[serde(default)] names: [String; 2], #[serde(default)] at: u64 }
impl Pending {
    /// The game shaped like a Lichess export with server analysis, for training::from_lichess.
    pub fn as_lichess(&self, analysis: Vec<Value>) -> Value {
        json!({"id":self.id,"variant":"standard","moves":self.moves,"lastMoveAt":self.at,"analysis":analysis,"players":{"white":{"user":{"name":self.names[0]}},"black":{"user":{"name":self.names[1]}}}})
    }
}

/// Counter keys a finished Lichess game (export JSON with SAN `moves`) adds for `user`, plus the game to evaluate when Lichess has no analysis.
/// `repertoire`: "side|san …" lines (study::Library::repertoire). Standard chess only.
pub fn scan_game(g: &Value, user: &str, repertoire: &BTreeSet<String>) -> (Vec<&'static str>, Option<Pending>) {
    if g["variant"].as_str().unwrap_or("standard") != "standard" { return (vec![], None) }
    let me = if g["players"]["white"]["user"]["id"].as_str().is_some_and(|u| u.eq_ignore_ascii_case(user)) { Color::White }
        else if g["players"]["black"]["user"]["id"].as_str().is_some_and(|u| u.eq_ignore_ascii_case(user)) { Color::Black } else { return (vec![], None) };
    let side = if me == Color::White { "white" } else { "black" };
    let won = g["winner"].as_str() == Some(side); let drawn = g["winner"].is_null() && !matches!(g["status"].as_str(), Some("aborted" | "noStart"));
    let mut pos = Chess::default(); let mut out = vec![]; let mut last = None; let mut plies = 0; let mut endings = BTreeSet::new();
    let mut path = String::new(); let mut book = 0; let mut in_book = true;
    for san in g["moves"].as_str().unwrap_or("").split_whitespace() {
        let Some(m) = san.parse::<SanPlus>().ok().and_then(|s| s.san.to_move(&pos).ok()) else { return (vec![], None) };
        let mine = pos.turn() == me;
        if mine && m.promotion().is_some_and(|r| r != Role::Queen) && !out.contains(&"underpromotion") { out.push("underpromotion"); }
        if in_book {
            let next = if path.is_empty() { san.trim_end_matches(['+', '#']).to_owned() } else { format!("{path} {}", san.trim_end_matches(['+', '#'])) };
            if repertoire.contains(&format!("{side}|{next}")) { path = next; book += 1; } else { in_book = false; }
        }
        last = Some((mine, m.clone())); pos.play_unchecked(m); plies += 1;
        if let Some(c) = rook_ending(&pos) { endings.insert(c == me); }
    }
    if endings.contains(&false) && (won || drawn) { out.push("philidor"); }
    let analysed = g["analysis"].as_array().filter(|a| a.len() == plies);
    let name = |c: &str| g["players"][c]["user"]["name"].as_str().unwrap_or("").to_owned();
    let pending = Pending { id: g["id"].as_str().unwrap_or("").into(), moves: g["moves"].as_str().unwrap_or("").into(), white: me == Color::White, won,
        names: [name("white"), name("black")], at: g["lastMoveAt"].as_u64().or(g["createdAt"].as_u64()).unwrap_or(0) };
    if !won { return (out, analysed.is_none().then_some(pending)); }
    out.push("wins");
    if endings.contains(&true) { out.push("lucena"); }
    if plies < 40 { out.push("short-win"); }
    if book >= 6 { out.push("repertoire"); }
    let rating = |c: &str| g["players"][c]["rating"].as_i64();
    let opp = if me == Color::White { "black" } else { "white" };
    if g["rated"] == true && let (Some(a), Some(b)) = (rating(side), rating(opp)) && b >= a + 200 { out.push("upset"); }
    if g["status"] == "mate" && pos.is_checkmate() && let Some((true, m)) = &last {
        out.extend(mate_patterns(&pos));
        if m.is_en_passant() { out.push("ep-mate"); }
        if m.is_castle() { out.push("castle-mate"); }
        if m.role() == Role::Pawn { out.push("pawn-mate"); }
        let queens = |c: Color| pos.board().by_piece(Role::Queen.of(c)).count();
        if queens(me) == 0 && queens(!me) > 0 { out.push("queenless-mate"); }
    }
    // Lichess server analysis: one eval per ply, from White's side.
    if let Some(a) = analysed {
        let evals: Vec<i64> = std::iter::once(20).chain(a.iter().map(|e| crate::study::eval_cp(e).unwrap_or(0))).collect();
        out.extend(eval_detect(me == Color::White, &evals));
        return (out, None);
    }
    (out, Some(pending))
}

/// Lichess winning chances in [-1, 1] for a White-side centipawn score.
fn chances(cp: i64) -> f64 { 2.0 / (1.0 + (-0.003_682_08 * cp.clamp(-1000, 1000) as f64).exp()) - 1.0 }
/// Engine detectors of a won game: `evals` = White-side scores of the start and of the position after each ply.
pub fn eval_detect(white: bool, evals: &[i64]) -> Vec<&'static str> {
    let mine = |cp: i64| if white { cp } else { -cp };
    let mut out = vec![];
    if evals.iter().any(|e| mine(*e) <= -300) { out.push("comeback"); }
    // My moves start at ply 0 (White) or 1 (Black); a blunder drops my winning chances by 0.3 or more (Lichess threshold).
    let blunder = evals.windows(2).enumerate().filter(|(i, _)| (i % 2 == 0) == white).any(|(_, w)| chances(mine(w[0])) - chances(mine(w[1])) >= 0.3);
    if evals.len() > 40 && !blunder { out.push("clean-win"); }
    out
}
/// Evaluates a pending won game with local Stockfish; None when Stockfish is unavailable or fails.
/// Engine detectors (won games only) and a Lichess-shaped analysis: per ply the eval after it, the best move and line before it,
/// and a judgment by the drop in the mover's winning chances (0.1 inaccuracy, 0.2 mistake, 0.3 blunder, as on Lichess).
pub async fn analyse(engine: &crate::engine::Engine, p: &Pending) -> Option<(Vec<&'static str>, Vec<Value>)> {
    let mut pos = Chess::default(); let mut positions = vec![pos.clone()];
    for san in p.moves.split_whitespace() { let m = san.parse::<SanPlus>().ok()?.san.to_move(&pos).ok()?; pos.play_unchecked(m); positions.push(pos.clone()); }
    let (mut evals, mut found) = (vec![], vec![]);
    for pos in &positions {
        // A mated position is the best possible score for the mating side, not the engine's "mate 0".
        if pos.is_checkmate() { evals.push(if pos.turn() == Color::White { -10_000 } else { 10_000 }); found.push(Value::Null); continue; }
        let fen = shakmaty::fen::Fen::from_position(pos, shakmaty::EnPassantMode::Legal).to_string();
        let v = engine.eval_local(&fen, ENGINE_DEPTH).await?.ok()?;
        evals.push(crate::study::eval_cp(&v).unwrap_or(0)); found.push(v);
    }
    Some((if p.won { eval_detect(p.white, &evals) } else { vec![] }, judge(&evals, &found)))
}
fn judge(evals: &[i64], found: &[Value]) -> Vec<Value> {
    (1..evals.len()).map(|i| {
        let sign = if i % 2 == 1 { 1.0 } else { -1.0 };
        let drop = sign * (chances(evals[i - 1]) - chances(evals[i]));
        let mut e = json!({"eval": evals[i]});
        if let Some(b) = found[i - 1]["best"].as_str() { e["best"] = json!(b); }
        if let Some(pv) = found[i - 1]["pv"].as_array() { e["variation"] = json!(pv.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")); }
        let name = if drop >= 0.3 { "Blunder" } else if drop >= 0.2 { "Mistake" } else if drop >= 0.1 { "Inaccuracy" } else { "" };
        if !name.is_empty() {
            e["judgment"] = json!({"name": name});
            if let Some(pv) = found[i]["pv"].as_array() { e["refutation"] = json!(pv.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")); }
        }
        e
    }).collect()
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
    #[serde(default)]
    scan_version: u32,
    /// Won games waiting for local Stockfish.
    #[serde(default)]
    pending: Vec<Pending>,
}
/// Lichess data fetched outside the lock.
#[derive(Default)]
pub struct Fetched { games: Vec<(String, Vec<&'static str>, Option<Pending>)>, next: Option<u64>, peaks: BTreeMap<String, u32>, pub analysed: Vec<Value> }

impl Book {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() { return Ok(Self { version: 1, scan_version: SCAN_VERSION, ..Self::default() }); }
        let mut b: Self = serde_json::from_slice(&std::fs::read(path)?).map_err(|e| anyhow::anyhow!("Invalid achievements file; kept for recovery: {e}"))?;
        if b.version != 1 { bail!("Unsupported achievements version"); }
        if b.scan_version < SCAN_VERSION {
            // New game detectors: count the history again; ratings and XP facts are kept, reached tiers stay.
            b.counts.retain(|k, _| k == "streak" || k == "xp" || k.starts_with("xp:") || k.starts_with("rating-"));
            b.games.clear(); b.pending.clear(); b.games_sync = 0; b.scan_version = SCAN_VERSION;
        }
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
        for (id, keys, pending) in f.games { if self.games.insert(id) { self.count(&keys); self.pending.extend(pending); } }
        for (k, v) in f.peaks { self.at_least(&k, v); }
        if let Some(n) = f.next { self.games_sync = n; }
        self.last_sync = clock.now_ms; self.sync_status = "ok".into();
    }
    pub fn sync_failed(&mut self, clock: &Clock, why: &str) { self.last_sync = clock.now_ms; self.sync_status = why.into(); }
    pub fn sync_pointer(&self) -> u64 { self.games_sync }
    fn count(&mut self, keys: &[&str]) { for k in keys { *self.counts.entry((*k).into()).or_default() += 1; } }
    /// The next games to evaluate with local Stockfish (oldest first).
    pub fn pending_batch(&self) -> Vec<Pending> { self.pending.iter().take(ENGINE_BATCH).cloned().collect() }
    /// Engine results for pending games; a game analysed twice (two runs racing) counts once.
    pub fn analysed(&mut self, results: Vec<(String, Vec<&'static str>)>) {
        for (id, keys) in results { if let Some(i) = self.pending.iter().position(|p| p.id == id) { self.pending.remove(i); self.count(&keys); } }
    }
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
    /// Every tier reached: ("id:tier", rarity, name), for the gem rewards.
    pub fn tiers(&self) -> Vec<(String, &'static str, &'static str)> {
        DEFS.iter().flat_map(|d| (0..self.unlocked.get(d.id).map_or(0, Vec::len)).map(move |i| (format!("{}:{i}", d.id), d.rarity, d.name))).collect()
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
        json!({"items": items, "earned": earned, "total": total, "games": self.games.len(), "pending": self.pending.len(), "lichess": {"status": self.sync_status, "last_sync": self.last_sync}})
    }
}
/// Notification text for newly unlocked tiers; one summary line when a sync unlocks many at once.
pub fn announce(fresh: &[(String, &str)]) -> Option<String> {
    match fresh.len() { 0 => None, 1..=3 => Some(fresh.iter().map(|(n, m)| format!("🏆 {n} — {m}")).collect::<Vec<_>>().join("\n")), n => Some(format!("🏆 {n} achievements unlocked — open the trophy case (h)")) }
}

/// Lichess games since `since` (oldest first, up to 500 per call; the whole history fills in over several syncs) and rating peaks.
pub async fn fetch(api: &crate::lichess::Api, user: &str, since: u64, repertoire: &BTreeSet<String>) -> Result<Fetched> {
    let mut f = Fetched::default(); let mut from = since; let mut oldest_open: Option<u64> = None; let mut newest = None;
    for page in 0..5 {
        if page > 0 { tokio::time::sleep(std::time::Duration::from_secs(2)).await; }
        let items = api.get_ndjson(&format!("/api/games/user/{user}?since={from}&max=100&sort=dateAsc&moves=true&tags=false&clocks=false&evals=true&opening=false")).await?;
        for g in &items {
            let (Some(id), Some(created)) = (g["id"].as_str(), g["createdAt"].as_u64()) else { continue };
            newest = Some(newest.unwrap_or(0).max(created));
            match g["status"].as_str().unwrap_or("") {
                "created" | "started" => oldest_open = Some(oldest_open.map_or(created, |o: u64| o.min(created))),
                "aborted" | "noStart" => {}
                _ => { let (keys, pending) = scan_game(g, user, repertoire); f.games.push((id.into(), keys, pending)); if g["analysis"].is_array() { f.analysed.push(g.clone()); } }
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
    fn keys(g: &Value) -> Vec<&'static str> { scan_game(g, "me", &BTreeSet::new()).0 }
    #[test]
    fn games_count_wins_short_wins_patterns_and_underpromotion() {
        let smothered = "e4 c6 d4 d5 Nc3 dxe4 Nxe4 Nd7 Qe2 Ngf6 Nd6#";
        assert_eq!(scan_game(&game(smothered, "me", "white", "mate"), "Me", &BTreeSet::new()).0, vec!["wins", "short-win", "mate-smothered"]);
        assert_eq!(keys(&game(smothered, "rival2", "white", "mate")), Vec::<&str>::new(), "not my game");
        assert_eq!(keys(&json!({"variant": "chess960", "moves": smothered})), Vec::<&str>::new());
        let lost = scan_game(&game("e4 e5", "me", "black", "resign"), "me", &BTreeSet::new()); assert!(lost.0.is_empty() && lost.1.as_ref().is_some_and(|p| !p.won), "a loss adds no counter but waits for the engine (mistakes)");
        let shaped = lost.1.unwrap().as_lichess(vec![json!({"eval": 20})]); assert_eq!((shaped["moves"].as_str(), shaped["analysis"][0]["eval"].as_i64()), (Some("e4 e5"), Some(20)));
        let j = judge(&[20, 30, 400, 380], &[json!({"best":"e2e4","pv":["e4"]}), json!({"best":"d7d5","pv":["d5","exd5"]}), json!({"pv":["Qh5","g6"]}), Value::Null]);
        assert_eq!(j[1]["refutation"].as_str(), Some("Qh5 g6"));
        assert_eq!((j[0]["judgment"].is_null(), j[1]["judgment"]["name"].as_str(), j[1]["best"].as_str(), j[1]["variation"].as_str(), j[2]["judgment"].is_null()), (true, Some("Blunder"), Some("d7d5"), Some("d5 exd5"), true));
        assert_eq!(scan_game(&game(smothered, "me", "white", "mate"), "me", &BTreeSet::new()).1.map(|p| p.id), Some("g".into()), "a win without Lichess analysis waits for the engine");
        // White underpromotes (bxa8=N), then wins on time.
        let promo = "e4 d5 exd5 c6 dxc6 Qb6 cxb7 Qxb2 bxa8=N";
        assert_eq!(keys(&game(promo, "me", "white", "outoftime")), vec!["underpromotion", "wins", "short-win"]);
    }
    #[test]
    fn secret_mates_upsets_and_repertoire() {
        // Ed. Lasker - Thomas, London 1912: queen sacrifice, king hunt, mate by castling.
        let lasker = "d4 e6 Nf3 f5 Nc3 Nf6 Bg5 Be7 Bxf6 Bxf6 e4 fxe4 Nxe4 b6 Ne5 O-O Bd3 Bb7 Qh5 Qe7 Qxh7+ Kxh7 Nxf6+ Kh6 Neg4+ Kg5 h4+ Kf4 g3+ Kf3 Be2+ Kg2 Rh2+ Kg1 O-O-O#";
        let k = keys(&game(lasker, "me", "white", "mate"));
        assert!(k.contains(&"castle-mate") && k.contains(&"queenless-mate") && !k.contains(&"pawn-mate"), "{k:?}");
        let mut rated = game("e4 e5 Qh5 Nc6 Bc4 Nf6 Qxf7#", "me", "white", "mate"); rated["rated"] = json!(true);
        rated["players"]["white"]["rating"] = json!(1500); rated["players"]["black"]["rating"] = json!(1700);
        assert!(keys(&rated).contains(&"upset")); rated["players"]["black"]["rating"] = json!(1699); assert!(!keys(&rated).contains(&"upset"));
        let rep: BTreeSet<String> = ["e4", "e4 e5", "e4 e5 Qh5", "e4 e5 Qh5 Nc6", "e4 e5 Qh5 Nc6 Bc4", "e4 e5 Qh5 Nc6 Bc4 Nf6"].iter().map(|l| format!("white|{l}")).collect();
        assert!(scan_game(&rated, "me", &rep).0.contains(&"repertoire"));
        let short: BTreeSet<String> = rep.iter().take(5).cloned().collect(); assert!(!scan_game(&rated, "me", &short).0.contains(&"repertoire"), "5 plies are not enough");
        let black: BTreeSet<String> = rep.iter().map(|l| l.replace("white|", "black|")).collect(); assert!(!scan_game(&rated, "me", &black).0.contains(&"repertoire"), "my colour only");
    }
    #[test]
    fn rook_endings_by_material() {
        let pos = |f: &str| f.parse::<Fen>().unwrap().into_position::<Chess>(CastlingMode::Standard).unwrap();
        assert_eq!(rook_ending(&pos("1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1")), Some(Color::White), "Lucena");
        assert_eq!(rook_ending(&pos("4k3/7r/8/3KP3/8/8/8/R7 b - - 0 1")), Some(Color::White));
        assert_eq!(rook_ending(&pos("4k3/7r/8/3KP3/8/8/P7/R7 b - - 0 1")), None, "two pawns");
        assert_eq!(rook_ending(&pos("4k3/7r/8/3KP3/8/8/8/RN6 b - - 0 1")), None, "a knight");
    }
    #[test]
    fn engine_detectors_from_evals() {
        let flat: Vec<i64> = vec![20; 45];
        assert_eq!(eval_detect(true, &flat), vec!["clean-win"]);
        assert_eq!(eval_detect(true, &flat[..30]), Vec::<&str>::new(), "too short for a clean sheet");
        // evals[i] -> evals[i + 1] is ply i, White's when i is even: White's 5th move (ply 8) drops to -4, White's ply 10 restores it.
        let mut down = flat.clone(); down[9] = -400; down[10] = -400;
        assert_eq!(eval_detect(true, &down), vec!["comeback"], "White blundered into -4, then won");
        assert_eq!(eval_detect(false, &down), vec!["clean-win"], "Black never dropped: the swing came from White's moves");
        let mut mated = flat.clone(); mated.push(10_000); assert_eq!(eval_detect(true, &mated), vec!["clean-win"], "the mating move is no blunder");

    }
    #[test]
    fn tiers_unlock_once_and_album_counts_distinct_patterns() {
        let c = Clock::fixed(1_000, 0); let mut b = Book::load(Path::new("/nonexistent")).unwrap();
        let f = |ids: &[&str], keys: Vec<&'static str>| Fetched { games: ids.iter().map(|i| (i.to_string(), keys.clone(), None)).collect(), ..Fetched::default() };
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
