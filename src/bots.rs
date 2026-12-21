//! Named bots: a ladder of local Stockfish opponents, each with a strength and an opening book, played as drill sessions
//! (drills.rs records the results). Beating a bot unlocks the next one. "mirror" plays the other side of the user's repertoire.
//! Bosses: one per course stage (its exam has a "boss" item), and famous games where the bot plays the loser's historical moves;
//! leaving the line hands the game to a strong engine, and the game must still be won.
use serde_json::{Value, json};

/// `stage`: the course stage a boss guards; `side`: the colour the user must play ("" = any).
pub struct Bot { pub id: &'static str, pub name: &'static str, pub rating: u32, pub style: &'static str, pub elo: Option<u32>, pub skill: Option<u32>, pub depth: Option<u32>, pub book: &'static [&'static str], pub stage: &'static str, pub side: &'static str }
const fn weak(id: &'static str, name: &'static str, rating: u32, style: &'static str, skill: u32, depth: u32, book: &'static [&'static str]) -> Bot { Bot { id, name, rating, style, elo: None, skill: Some(skill), depth: Some(depth), book, stage: "", side: "" } }
const fn elo(id: &'static str, name: &'static str, rating: u32, style: &'static str, book: &'static [&'static str]) -> Bot { Bot { id, name, rating, style, elo: Some(rating), skill: None, depth: None, book, stage: "", side: "" } }
const fn boss(stage: &'static str, id: &'static str, name: &'static str, rating: u32, style: &'static str) -> Bot { Bot { stage, ..elo(id, name, rating, style, &[]) } }
const fn famous(id: &'static str, name: &'static str, side: &'static str, style: &'static str, book: &'static [&'static str]) -> Bot { Bot { side, ..elo(id, name, 2200, style, book) } }

/// Ratings below 1320 are estimates (skill 0 and a depth cap, like the Lichess AI levels); from 1320 they are Stockfish's UCI_Elo.
/// Book lines from the start position; "white|…" / "black|…" only when the bot has that colour, unprefixed lines either way.
pub const BOTS: &[Bot] = &[
    weak("pip", "Pip", 800, "Still learning how the pieces move. Grabs anything left hanging.", 0, 1, &["e4 e5 Qh5", "a4", "h4", "black|e4 a5", "black|d4 h5", "black|c4 e5"]),
    weak("rosa", "Rosa", 1000, "Loves a quick mate: the queen comes out early, aimed at f7.", 0, 3, &["e4 e5 Bc4 Nc6 Qh5", "e4 e5 Qh5 Nc6 Bc4", "black|e4 e5 Nf3 Nc6 Bc4 Nd4", "black|d4 e5", "black|c4 e5"]),
    weak("fabio", "Fabio", 1200, "Coffeehouse Italian: open lines, fast development, early attacks.", 3, 5, &["e4 e5 Nf3 Nc6 Bc4 Bc5 c3 Nf6 d4", "e4 e5 Nf3 Nc6 Bc4 Bc5", "black|d4 d5 c4 e6", "black|c4 e5 Nc3 Nf6", "black|Nf3 d5"]),
    elo("clara", "Clara", 1400, "Romantic gambiteer: sacrifices first, asks questions later.", &["e4 e5 f4 exf4 Nf3 g5 h4", "e4 e5 Nf3 Nc6 Bc4 Bc5 b4", "e4 e5 Nf3 Nc6 Bc4 Nf6 Ng5 d5 exd5 Na5", "black|d4 d5 c4 e5", "black|e4 c5 Nf3 Nc6 d4 cxd4 Nxd4 e5"]),
    elo("otto", "Otto", 1600, "Steinitz school: solid, patient, collects small advantages.", &["e4 e5 Nf3 Nc6 Bb5 a6 Ba4 Nf6 O-O Be7 Re1 b5 Bb3 d6", "d4 d5 c4 e6 Nc3 Nf6 Bg5 Be7 e3 O-O Nf3", "black|e4 e6 d4 d5", "black|c4 e5", "black|Nf3 d5 d4"]),
    elo("ilse", "Ilse", 1800, "Hypermodern: lets you take the centre, then undermines it.", &["white|Nf3 d5 c4", "white|Nf3 Nf6 c4", "black|e4 Nf6 e5 Nd5 d4 d6", "black|d4 Nf6 c4 g6 Nc3 Bg7 e4 d6", "black|e4 g6 d4 Bg7", "black|c4 g6"]),
    elo("mirror", "Mirror", 1900, "Studied your notebooks: plays the other side of your repertoire, then on its own.", &[]),
    elo("boris", "Boris", 2100, "Soviet school: deep preparation, sharp Sicilians, iron endgames.", &["e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6 Nc3 a6", "black|d4 Nf6 c4 e6 Nc3 Bb4", "white|d4 d5 c4 e6 Nc3 Nf6 Bg5", "white|e4 c5 Nf3 d6 d4 cxd4 Nxd4", "black|c4 c5", "black|Nf3 Nf6"]),
    elo("kaissa", "Kaissa", 2500, "The muse of chess. No book, no mercy.", &[]),
];

pub const BOSSES: &[Bot] = &[
    boss("1", "boss-1", "The Gatekeeper", 1200, "Stage 1 boss: punishes every piece left hanging."),
    boss("2", "boss-2", "The Tactician", 1600, "Stage 2 boss: short combinations, both ways."),
    boss("3", "boss-3", "The Strategist", 2000, "Stage 3 boss: plans, structures and patience."),
    boss("4", "boss-4", "The Calculator", 2200, "Stage 4 boss: deep calculation and real endgame theory."),
    boss("5", "boss-5", "The Master", 2400, "Stage 5 boss: master-level decisions."),
    boss("6", "boss-6", "The Champion", 2700, "Stage 6 boss: the last door."),
    famous("opera", "Opera Game (1858)", "white", "Be Morphy against the Duke and the Count. Leave the line and the engine defends for them.", &["black|e4 e5 Nf3 d6 d4 Bg4 dxe5 Bxf3 Qxf3 dxe5 Bc4 Nf6 Qb3 Qe7 Nc3 c6 Bg5 b5 Nxb5 cxb5 Bxb5+ Nbd7 O-O-O Rd8 Rxd7 Rxd7 Rd1 Qe6 Bxd7+ Nxd7 Qb8+ Nxb8 Rd8#"]),
    famous("immortal", "Immortal Game (1851)", "white", "Be Anderssen: give up both rooks and the queen, then mate.", &["black|e4 e5 f4 exf4 Bc4 Qh4+ Kf1 b5 Bxb5 Nf6 Nf3 Qh6 d3 Nh5 Nh4 Qg5 Nf5 c6 g4 Nf6 Rg1 cxb5 h4 Qg6 h5 Qg5 Qf3 Ng8 Bxf4 Qf6 Nc3 Bc5 Nd5 Qxb2 Bd6 Bxg1 e5 Qxa1+ Ke2 Na6 Nxg7+ Kd8 Qf6+ Nxf6 Be7#"]),
    famous("evergreen", "Evergreen Game (1852)", "white", "Be Anderssen again: the Evans Gambit and a mating net.", &["black|e4 e5 Nf3 Nc6 Bc4 Bc5 b4 Bxb4 c3 Ba5 d4 exd4 O-O d3 Qb3 Qf6 e5 Qg6 Re1 Nge7 Ba3 b5 Qxb5 Rb8 Qa4 Bb6 Nbd2 Bb7 Ne4 Qf5 Bxd3 Qh5 Nf6+ gxf6 exf6 Rg8 Rad1 Qxf3 Rxe7+ Nxe7 Qxd7+ Kxd7 Bf5+ Ke8 Bd7+ Kf8 Bxe7#"]),
    famous("century", "Game of the Century (1956)", "black", "Be the 13-year-old Fischer: the queen sacrifice against Byrne.", &["white|Nf3 Nf6 c4 g6 Nc3 Bg7 d4 O-O Bf4 d5 Qb3 dxc4 Qxc4 c6 e4 Nbd7 Rd1 Nb6 Qc5 Bg4 Bg5 Na4 Qa3 Nxc3 bxc3 Nxe4 Bxe7 Qb6 Bc4 Nxc3 Bc5 Rfe8+ Kf1 Be6 Bxb6 Bxc4+ Kg1 Ne2+ Kf1 Nxd4+ Kg1 Ne2+ Kf1 Nc3+ Kg1 axb6 Qb4 Ra4 Qxb6 Nxd1 h3 Rxa2 Kh2 Nxf2 Re1 Rxe1 Qd8+ Bf8 Nxe1 Bd5 Nf3 Ne4 Qb8 b5 h4 h5 Ne5 Kg7 Kg1 Bc5+ Kf1 Ng3+ Ke1 Bb4+ Kd1 Bb3+ Kc1 Ne2+ Kb1 Nc3+ Kc1 Rc2#"]),
];

pub fn get(id: &str) -> Option<&'static Bot> { BOTS.iter().chain(BOSSES).find(|b| b.id == id) }
pub fn is_boss(id: &str) -> bool { BOSSES.iter().any(|b| b.id == id) }

/// Ladder rows; `won(id)` = games won against that bot. The first bot is always open, each next one once the previous is beaten.
pub fn ladder(record: impl Fn(&str) -> [u32; 3]) -> Value {
    let rows: Vec<Value> = BOTS.iter().enumerate().map(|(i, b)| {
        let [won, drawn, lost] = record(b.id);
        let unlocked = i == 0 || record(BOTS[i - 1].id)[0] > 0;
        json!({"id":b.id,"name":b.name,"rating":b.rating,"estimate":b.elo.is_none(),"style":b.style,"won":won,"drawn":drawn,"lost":lost,"unlocked":unlocked})
    }).collect();
    let bosses: Vec<Value> = BOSSES.iter().map(|b| {
        let [won, drawn, lost] = record(b.id);
        json!({"id":b.id,"name":b.name,"rating":b.rating,"estimate":false,"style":b.style,"won":won,"drawn":drawn,"lost":lost,"unlocked":true,"boss":true,"stage":b.stage,"side":b.side})
    }).collect();
    json!({"bots": rows, "bosses": bosses, "beaten": BOTS.iter().filter(|b| record(b.id)[0] > 0).count(), "total": BOTS.len()})
}
pub fn unlocked(id: &str, record: impl Fn(&str) -> [u32; 3]) -> bool {
    is_boss(id) || BOTS.iter().position(|b| b.id == id).is_some_and(|i| i == 0 || record(BOTS[i - 1].id)[0] > 0)
}

/// Next book move (SAN) after `sans`: one of the lines that start with the moves played so far and go on, picked by `seed`.
pub fn book_move<'a>(lines: impl IntoIterator<Item = &'a str>, sans: &[String], seed: u64) -> Option<String> {
    let bare = |s: &str| s.trim_end_matches(['+', '#']).to_owned();
    let played: Vec<String> = sans.iter().map(|s| bare(s)).collect();
    let mut next: Vec<String> = lines.into_iter().filter_map(|l| {
        let t: Vec<String> = l.split_whitespace().map(bare).collect();
        (t.len() > played.len() && t[..played.len()] == played[..]).then(|| t[played.len()].clone())
    }).collect();
    next.sort(); next.dedup();
    (!next.is_empty()).then(|| next[(seed % next.len() as u64) as usize].clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use shakmaty::{Chess, Position, san::SanPlus};
    #[test]
    fn books_are_legal_and_ladder_unlocks_in_order() {
        for b in BOTS.iter().chain(BOSSES) { for l in b.book {
            let mut pos = Chess::default();
            for s in l.split_once('|').map_or(*l, |x| x.1).split_whitespace() { let m = s.parse::<SanPlus>().ok().and_then(|x| x.san.to_move(&pos).ok()).unwrap_or_else(|| panic!("{}: {l}: {s}", b.id)); pos.play_unchecked(m); }
            if !b.side.is_empty() { assert!(pos.is_checkmate(), "{} ends in mate", b.id); assert_eq!(l.split('|').next(), Some(if b.side == "white" { "black" } else { "white" })); }
        } }
        assert!(unlocked("boss-3", |_| [0, 0, 0]) && is_boss("opera") && !is_boss("pip") && get("century").is_some());
        let none = |_: &str| [0, 0, 0];
        assert!(unlocked("pip", none) && !unlocked("rosa", none) && !unlocked("nope", none));
        let pip = |id: &str| if id == "pip" { [1, 0, 2] } else { [0, 0, 0] };
        assert!(unlocked("rosa", pip) && !unlocked("fabio", pip));
        let l = ladder(pip); assert_eq!((l["beaten"].clone(), l["bots"][1]["unlocked"].clone(), l["bots"][0]["lost"].clone()), (json!(1), json!(true), json!(2)));
    }
    #[test]
    fn book_follows_played_moves() {
        let lines = ["e4 e5 Nf3 Nc6", "e4 e5 Nf3 Nf6", "d4 d5"];
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(book_move(lines, &s(&["e4", "e5", "Nf3"]), 0).as_deref(), Some("Nc6"));
        assert_eq!(book_move(lines, &s(&["e4", "e5", "Nf3"]), 1).as_deref(), Some("Nf6"));
        assert_eq!(book_move(lines, &s(&[]), 0).as_deref(), Some("d4"));
        assert_eq!(book_move(lines, &s(&["c4"]), 0), None);
        assert_eq!(book_move(["e4 e5 Qh5 Nc6 Qxf7"], &s(&["e4", "e5", "Qh5", "Nc6"]), 0).as_deref(), Some("Qxf7"));
        assert_eq!(book_move(["Nf3 d5 c4 d4 b4"], &s(&["Nf3", "d5", "c4", "d4"]), 0).as_deref(), Some("b4"));
    }
}
