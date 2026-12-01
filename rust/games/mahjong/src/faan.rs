//! The faan table (Hong Kong style, simplified) and payments.
//!
//! | Faan | For |
//! | --- | --- |
//! | 1 | Self-drawn |
//! | 1 | Concealed hand (no claimed sets; concealed kongs are fine) |
//! | 1 | Each pung or kong of dragons |
//! | 1 | Pung of your seat wind; 1 more for the prevailing wind |
//! | 1 | Each flower or season with your seat's number; 1 for no bonus tiles at all |
//! | 1 | All chows |
//! | 3 | All pungs |
//! | 3 | Mixed one suit (one suit plus honours) |
//! | 7 | Pure one suit |
//! | 4 | Seven pairs |
//! | 5 | Small dragons (two dragon pungs and a dragon pair; replaces their pung faan) |
//! | 8 | Great dragons (three dragon pungs; replaces their pung faan) |
//! | 1 | Last tile (winning on the wall's last tile or the discard after it) |
//! | 1 | Replacement tile (self-drawn after a kong or a flower) |
//! | 1 | Robbing the kong |
//! | 10 | Limit hands: Thirteen orphans, All honours, Great four winds, Heavenly hand |
//!
//! A hand is worth at most 10 faan (the limit).

use serde::{Deserialize, Serialize};

use crate::tiles::*;
use crate::{Meld, MeldKind};

pub const LIMIT: u8 = 10;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Line {
    pub name: String,
    pub faan: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Score {
    /// Capped at [`LIMIT`].
    pub faan: u8,
    pub lines: Vec<Line>,
}

/// Everything that decides a winning hand's faan.
#[derive(Clone, Debug)]
pub struct Win<'a> {
    /// Concealed tiles including the winning tile.
    pub concealed: Counts,
    pub melds: &'a [Meld],
    pub flowers: &'a [Tile],
    /// 0 East … 3 North.
    pub seat_wind: u8,
    pub prevailing: u8,
    pub self_drawn: bool,
    pub last_tile: bool,
    pub replacement: bool,
    pub robbed: bool,
    pub heavenly: bool,
}

fn line(name: &str, faan: u8) -> Line {
    Line { name: name.into(), faan }
}

#[derive(Clone, Copy, PartialEq)]
enum S {
    Chow(Tile),
    Pung(Tile),
}

/// The best score for a winning hand, or None when it isn't complete.
pub fn score(w: &Win) -> Option<Score> {
    let k = 4 - w.melds.len();
    let mut best: Option<Score> = None;
    let mut consider = |s: Score| {
        if best.as_ref().map_or(true, |b| s.faan > b.faan || (s.faan == b.faan && s.lines.len() > b.lines.len())) {
            best = Some(s);
        }
    };
    let exposed: Vec<S> = w
        .melds
        .iter()
        .map(|m| match m.kind {
            MeldKind::Chow => S::Chow(m.tile),
            _ => S::Pung(m.tile),
        })
        .collect();
    for (pair, sets) in decompositions(&w.concealed, k) {
        let mut all = exposed.clone();
        all.extend(sets.iter().map(|s| match *s {
            Set::Chow(t) => S::Chow(t),
            Set::Pung(t) => S::Pung(t),
        }));
        consider(regular(w, &all, pair));
    }
    if k == 4 && is_seven_pairs(&w.concealed) {
        consider(special(w, "Seven pairs", 4));
    }
    if k == 4 && is_thirteen_orphans(&w.concealed) {
        consider(special(w, "Thirteen orphans", LIMIT));
    }
    best
}

fn all_tiles(w: &Win) -> Vec<Tile> {
    let mut v = vec![];
    for (t, &n) in w.concealed.iter().enumerate() {
        for _ in 0..n {
            v.push(t as Tile);
        }
    }
    for m in w.melds {
        match m.kind {
            MeldKind::Chow => v.extend([m.tile, m.tile + 1, m.tile + 2]),
            _ => v.extend([m.tile; 3]),
        }
    }
    v
}

fn concealed_hand(w: &Win) -> bool {
    w.melds.iter().all(|m| m.kind == MeldKind::ConcealedKong)
}

/// Lines every hand shares: how it was won, bonus tiles, suits.
fn common(w: &Win, lines: &mut Vec<Line>) {
    if w.self_drawn {
        lines.push(line("Self-drawn", 1));
    }
    if concealed_hand(w) {
        lines.push(line("Concealed hand", 1));
    }
    if w.flowers.is_empty() {
        lines.push(line("No flowers", 1));
    }
    for &f in w.flowers {
        if bonus_num(f) == w.seat_wind + 1 {
            lines.push(line(if f < SEASON1 { "Own flower" } else { "Own season" }, 1));
        }
    }
    let tiles = all_tiles(w);
    let honours = tiles.iter().any(|&t| is_honour(t));
    let mut suits: Vec<u8> = tiles.iter().filter(|&&t| is_suit(t)).map(|&t| suit(t)).collect();
    suits.sort_unstable();
    suits.dedup();
    if suits.len() == 1 {
        lines.push(if honours { line("Mixed one suit", 3) } else { line("Pure one suit", 7) });
    }
    if w.last_tile {
        lines.push(line("Last tile", 1));
    }
    if w.replacement && w.self_drawn {
        lines.push(line("Replacement tile", 1));
    }
    if w.robbed {
        lines.push(line("Robbing the kong", 1));
    }
}

/// Limit hands that don't depend on the split into sets.
fn limits(w: &Win, lines: &mut Vec<Line>) {
    let tiles = all_tiles(w);
    if tiles.iter().all(|&t| is_honour(t)) {
        lines.push(line("All honours", LIMIT));
    }
    if w.heavenly {
        lines.push(line("Heavenly hand", LIMIT));
    }
}

fn finish(lines: Vec<Line>) -> Score {
    let sum: u32 = lines.iter().map(|l| l.faan as u32).sum();
    Score { faan: sum.min(LIMIT as u32) as u8, lines }
}

fn special(w: &Win, name: &str, faan: u8) -> Score {
    let mut lines = vec![line(name, faan)];
    limits(w, &mut lines);
    if faan < LIMIT {
        common(w, &mut lines);
    }
    finish(lines)
}

fn regular(w: &Win, sets: &[S], pair: Tile) -> Score {
    let mut lines = vec![];
    let pungs: Vec<Tile> = sets.iter().filter_map(|s| if let S::Pung(t) = s { Some(*t) } else { None }).collect();
    let winds = pungs.iter().filter(|&&t| is_wind(t)).count();
    if winds == 4 {
        lines.push(line("Great four winds", LIMIT));
    }
    limits(w, &mut lines);
    if lines.iter().any(|l| l.faan >= LIMIT) {
        return finish(lines);
    }
    let dragons: Vec<Tile> = pungs.iter().copied().filter(|&t| is_dragon(t)).collect();
    if dragons.len() == 3 {
        lines.push(line("Great dragons", 8));
    } else if dragons.len() == 2 && is_dragon(pair) {
        lines.push(line("Small dragons", 5));
    } else {
        for d in dragons {
            lines.push(line(["Red dragon pung", "Green dragon pung", "White dragon pung"][(d - RED) as usize], 1));
        }
    }
    if pungs.contains(&(EAST + w.seat_wind)) {
        lines.push(line("Seat wind", 1));
    }
    if pungs.contains(&(EAST + w.prevailing)) {
        lines.push(line("Prevailing wind", 1));
    }
    if sets.iter().all(|s| matches!(s, S::Chow(_))) {
        lines.push(line("All chows", 1));
    }
    if pungs.len() == 4 {
        lines.push(line("All pungs", 3));
    }
    common(w, &mut lines);
    finish(lines)
}

/// Points for one payer: 2^faan (the faan already capped at the limit).
pub fn unit(faan: u8) -> i64 {
    1i64 << faan.min(LIMIT)
}

/// Who pays what: on a discard (or a robbed kong) the discarder pays
/// double; self-drawn, each other player pays once.
pub fn payments(winner: usize, from: Option<usize>, faan: u8) -> [i64; 4] {
    let u = unit(faan);
    let mut p = [0i64; 4];
    match from {
        Some(d) => {
            p[d] -= 2 * u;
            p[winner] += 2 * u;
        }
        None => {
            for (i, x) in p.iter_mut().enumerate() {
                if i != winner {
                    *x -= u;
                }
            }
            p[winner] += 3 * u;
        }
    }
    p
}
