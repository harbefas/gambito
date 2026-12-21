//! Named bots: a ladder of local Stockfish opponents, each with a strength and an opening book, played as drill sessions
//! (drills.rs records the results). Beating a bot unlocks the next one. "mirror" plays the other side of the user's repertoire.
use serde_json::{Value, json};

pub struct Bot { pub id: &'static str, pub name: &'static str, pub rating: u32, pub style: &'static str, pub elo: Option<u32>, pub skill: Option<u32>, pub depth: Option<u32>, pub book: &'static [&'static str] }
const fn weak(id: &'static str, name: &'static str, rating: u32, style: &'static str, skill: u32, depth: u32, book: &'static [&'static str]) -> Bot { Bot { id, name, rating, style, elo: None, skill: Some(skill), depth: Some(depth), book } }
const fn elo(id: &'static str, name: &'static str, rating: u32, style: &'static str, book: &'static [&'static str]) -> Bot { Bot { id, name, rating, style, elo: Some(rating), skill: None, depth: None, book } }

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

pub fn get(id: &str) -> Option<&'static Bot> { BOTS.iter().find(|b| b.id == id) }

/// Ladder rows; `won(id)` = games won against that bot. The first bot is always open, each next one once the previous is beaten.
pub fn ladder(record: impl Fn(&str) -> [u32; 3]) -> Value {
    let rows: Vec<Value> = BOTS.iter().enumerate().map(|(i, b)| {
        let [won, drawn, lost] = record(b.id);
        let unlocked = i == 0 || record(BOTS[i - 1].id)[0] > 0;
        json!({"id":b.id,"name":b.name,"rating":b.rating,"estimate":b.elo.is_none(),"style":b.style,"won":won,"drawn":drawn,"lost":lost,"unlocked":unlocked})
    }).collect();
    json!({"bots": rows, "beaten": BOTS.iter().filter(|b| record(b.id)[0] > 0).count(), "total": BOTS.len()})
}
pub fn unlocked(id: &str, record: impl Fn(&str) -> [u32; 3]) -> bool {
    BOTS.iter().position(|b| b.id == id).is_some_and(|i| i == 0 || record(BOTS[i - 1].id)[0] > 0)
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
    use shakmaty::{Chess, Position, san::San};
    #[test]
    fn books_are_legal_and_ladder_unlocks_in_order() {
        for b in BOTS { for l in b.book {
            let mut pos = Chess::default();
            for s in l.split_once('|').map_or(*l, |x| x.1).split_whitespace() { let m = s.parse::<San>().ok().and_then(|x| x.to_move(&pos).ok()).unwrap_or_else(|| panic!("{}: {l}: {s}", b.id)); pos.play_unchecked(m); }
        } }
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
