//! Tiles, hand shapes and shanten.
//!
//! A tile is its kind, 0..42:
//! - 0..9 dots 1–9, 9..18 bamboo 1–9, 18..27 characters 1–9,
//! - 27..31 winds East, South, West, North,
//! - 31..34 dragons Red, Green, White,
//! - 34..38 flowers 1–4, 38..42 seasons 1–4 (bonus tiles, one of each).
//!
//! Hands are analysed as count arrays over the 34 playing kinds.

pub type Tile = u8;
pub type Counts = [u8; KINDS];

/// Playing kinds (no bonus tiles).
pub const KINDS: usize = 34;
pub const EAST: Tile = 27;
pub const RED: Tile = 31;
pub const GREEN: Tile = 32;
pub const WHITE: Tile = 33;
pub const FLOWER1: Tile = 34;
pub const SEASON1: Tile = 38;

pub const ORPHANS: [Tile; 13] = [0, 8, 9, 17, 18, 26, 27, 28, 29, 30, 31, 32, 33];

pub fn is_suit(t: Tile) -> bool {
    t < 27
}
/// 0 dots, 1 bamboo, 2 characters.
pub fn suit(t: Tile) -> u8 {
    t / 9
}
/// 1..=9 for suit tiles.
pub fn num(t: Tile) -> u8 {
    t % 9 + 1
}
pub fn is_honour(t: Tile) -> bool {
    (27..34).contains(&t)
}
pub fn is_wind(t: Tile) -> bool {
    (27..31).contains(&t)
}
pub fn is_dragon(t: Tile) -> bool {
    (31..34).contains(&t)
}
pub fn is_bonus(t: Tile) -> bool {
    t >= 34
}
pub fn is_terminal(t: Tile) -> bool {
    is_suit(t) && (num(t) == 1 || num(t) == 9)
}
pub fn is_orphan(t: Tile) -> bool {
    is_terminal(t) || is_honour(t)
}
/// A flower or season's number, 1..=4 (it matches seat wind East..North).
pub fn bonus_num(t: Tile) -> u8 {
    (t - FLOWER1) % 4 + 1
}

/// The 144 tiles of a set.
pub fn full_set() -> Vec<Tile> {
    let mut v = Vec::with_capacity(144);
    for k in 0..KINDS as Tile {
        for _ in 0..4 {
            v.push(k);
        }
    }
    v.extend(FLOWER1..FLOWER1 + 8);
    v
}

pub fn counts(tiles: &[Tile]) -> Counts {
    let mut c = [0; KINDS];
    for &t in tiles {
        if (t as usize) < KINDS {
            c[t as usize] += 1;
        }
    }
    c
}

pub fn total(c: &Counts) -> usize {
    c.iter().map(|&x| x as usize).sum()
}

// ------------------------------------------------------------ win shapes

/// One set inside a concealed hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    /// A run, by its lowest tile.
    Chow(Tile),
    Pung(Tile),
}

/// Every way to split `c` into `melds` sets and one pair: (pair, sets).
pub fn decompositions(c: &Counts, melds: usize) -> Vec<(Tile, Vec<Set>)> {
    let mut out = vec![];
    if total(c) != melds * 3 + 2 {
        return out;
    }
    let mut c = *c;
    for p in 0..KINDS {
        if c[p] >= 2 {
            c[p] -= 2;
            let mut sets = vec![];
            split(&mut c, 0, &mut sets, &mut |sets| out.push((p as Tile, sets.to_vec())));
            c[p] += 2;
        }
    }
    out
}

fn split(c: &mut Counts, from: usize, sets: &mut Vec<Set>, found: &mut dyn FnMut(&[Set])) {
    let Some(i) = (from..KINDS).find(|&i| c[i] > 0) else {
        found(sets);
        return;
    };
    if c[i] >= 3 {
        c[i] -= 3;
        sets.push(Set::Pung(i as Tile));
        split(c, i, sets, found);
        sets.pop();
        c[i] += 3;
    }
    let t = i as Tile;
    if is_suit(t) && num(t) <= 7 && c[i + 1] > 0 && c[i + 2] > 0 {
        c[i] -= 1;
        c[i + 1] -= 1;
        c[i + 2] -= 1;
        sets.push(Set::Chow(t));
        split(c, i, sets, found);
        sets.pop();
        c[i] += 1;
        c[i + 1] += 1;
        c[i + 2] += 1;
    }
}

/// Seven different pairs (a concealed hand of 14).
pub fn is_seven_pairs(c: &Counts) -> bool {
    total(c) == 14 && c.iter().filter(|&&x| x == 2).count() == 7
}

/// One of each terminal and honour, plus one more of any of them.
pub fn is_thirteen_orphans(c: &Counts) -> bool {
    total(c) == 14 && ORPHANS.iter().all(|&t| c[t as usize] >= 1) && ORPHANS.iter().any(|&t| c[t as usize] == 2)
}

/// Whether `c` (concealed tiles, with `melds` sets still to make) is a
/// complete hand of any shape.
pub fn is_complete(c: &Counts, melds: usize) -> bool {
    if melds == 4 && (is_seven_pairs(c) || is_thirteen_orphans(c)) {
        return true;
    }
    if total(c) != melds * 3 + 2 {
        return false;
    }
    let mut c = *c;
    for p in 0..KINDS {
        if c[p] >= 2 {
            c[p] -= 2;
            let mut ok = false;
            split(&mut c, 0, &mut vec![], &mut |_| ok = true);
            c[p] += 2;
            if ok {
                return true;
            }
        }
    }
    false
}

/// Kinds that would complete a hand of `3·melds + 1` tiles (shape only).
pub fn waits(c: &Counts, melds: usize) -> Vec<Tile> {
    let mut c = *c;
    let mut out = vec![];
    for t in 0..KINDS {
        if c[t] >= 4 {
            continue;
        }
        c[t] += 1;
        if is_complete(&c, melds) {
            out.push(t as Tile);
        }
        c[t] -= 1;
    }
    out
}

// --------------------------------------------------------------- shanten
//
// Shanten: how many tiles a hand is away from ready (0 = ready, -1 =
// complete). Regular hands are split per suit into the best mixes of
// sets (m), partial sets (t) and a pair (p); the suits are then combined:
// shanten = 2·(k − m) − min(t, k − m) − p, for k sets still to make.

type Block = (u8, u8, u8); // (sets, partials, pair 0/1)

fn pareto(v: &mut Vec<Block>) {
    v.sort_unstable();
    v.dedup();
    let all = v.clone();
    // Only within the same pair flag: two suits can't both supply the pair.
    v.retain(|a| !all.iter().any(|b| b != a && b.0 >= a.0 && b.1 >= a.1 && b.2 == a.2));
}

fn suit_blocks(c: &mut [u8; 9], i: usize, m: u8, t: u8, p: u8, out: &mut Vec<Block>) {
    let Some(i) = (i..9).find(|&j| c[j] > 0) else {
        out.push((m, t, p));
        return;
    };
    if c[i] >= 3 {
        c[i] -= 3;
        suit_blocks(c, i, m + 1, t, p, out);
        c[i] += 3;
    }
    if i <= 6 && c[i + 1] > 0 && c[i + 2] > 0 {
        c[i] -= 1;
        c[i + 1] -= 1;
        c[i + 2] -= 1;
        suit_blocks(c, i, m + 1, t, p, out);
        c[i] += 1;
        c[i + 1] += 1;
        c[i + 2] += 1;
    }
    if c[i] >= 2 {
        c[i] -= 2;
        if p == 0 {
            suit_blocks(c, i, m, t, 1, out);
        }
        suit_blocks(c, i, m, t + 1, p, out);
        c[i] += 2;
    }
    if i <= 7 && c[i + 1] > 0 {
        c[i] -= 1;
        c[i + 1] -= 1;
        suit_blocks(c, i, m, t + 1, p, out);
        c[i] += 1;
        c[i + 1] += 1;
    }
    if i <= 6 && c[i + 2] > 0 {
        c[i] -= 1;
        c[i + 2] -= 1;
        suit_blocks(c, i, m, t + 1, p, out);
        c[i] += 1;
        c[i + 2] += 1;
    }
    // Leave one tile of this kind as a loose tile.
    let keep = c[i];
    c[i] = 0;
    suit_blocks(c, i + 1, m, t, p, out);
    c[i] = keep;
}

thread_local! {
    /// Suit patterns already analysed (the bot asks about the same ones
    /// over and over).
    static SUIT_CACHE: std::cell::RefCell<std::collections::HashMap<u32, Vec<Block>>> = Default::default();
}

fn suit_cached(mut a: [u8; 9]) -> Vec<Block> {
    let key = a.iter().fold(0u32, |k, &x| k * 5 + x as u32);
    if let Some(v) = SUIT_CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return v;
    }
    let mut out = vec![];
    suit_blocks(&mut a, 0, 0, 0, 0, &mut out);
    pareto(&mut out);
    SUIT_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 200_000 {
            c.clear();
        }
        c.insert(key, out.clone());
    });
    out
}

fn honour_blocks(c: &Counts) -> Vec<Block> {
    let (mut m, mut t) = (0u8, 0u8);
    for x in &c[27..34] {
        match x {
            3 | 4 => m += 1,
            2 => t += 1,
            _ => {}
        }
    }
    let mut v = vec![(m, t, 0)];
    if t > 0 {
        v.push((m, t - 1, 1));
    }
    v
}

/// The best blocks for each suit and the honours.
fn blocks(c: &Counts) -> [Vec<Block>; 4] {
    let mut res: [Vec<Block>; 4] = Default::default();
    for s in 0..3 {
        let mut a = [0u8; 9];
        a.copy_from_slice(&c[s * 9..s * 9 + 9]);
        res[s] = suit_cached(a);
    }
    res[3] = honour_blocks(c);
    res
}

fn combine(b: &[Vec<Block>; 4], k: usize) -> i32 {
    let k = k as i32;
    let mut best = 99;
    for x0 in &b[0] {
        for x1 in &b[1] {
            for x2 in &b[2] {
                for x3 in &b[3] {
                    let p = x0.2 + x1.2 + x2.2 + x3.2;
                    if p > 1 {
                        continue;
                    }
                    let m = (x0.0 + x1.0 + x2.0 + x3.0) as i32;
                    let t = (x0.1 + x1.1 + x2.1 + x3.1) as i32;
                    let m = m.min(k);
                    let s = 2 * (k - m) - t.min(k - m) - p as i32;
                    best = best.min(s);
                }
            }
        }
    }
    best
}

/// Shanten of a regular hand (k sets and a pair) from concealed tiles `c`.
pub fn shanten_regular(c: &Counts, k: usize) -> i32 {
    combine(&blocks(c), k)
}

/// Shanten when only tiles of suit `s` and honours count (one-suit hands).
pub fn shanten_one_suit(c: &Counts, k: usize, s: usize) -> i32 {
    let mut d = *c;
    for o in 0..3 {
        if o != s {
            d[o * 9..o * 9 + 9].fill(0);
        }
    }
    shanten_regular(&d, k)
}

/// Shanten of an all-pungs hand.
pub fn shanten_pungs(c: &Counts, k: usize) -> i32 {
    let k = k as i32;
    let m = (c.iter().filter(|&&x| x >= 3).count() as i32).min(k);
    let pairs = c.iter().filter(|&&x| x == 2).count() as i32;
    let r = k - m;
    2 * r - pairs.min(r) - i32::from(pairs > r)
}

pub fn shanten_seven_pairs(c: &Counts) -> i32 {
    let pairs = c.iter().filter(|&&x| x >= 2).count() as i32;
    let kinds = c.iter().filter(|&&x| x >= 1).count() as i32;
    6 - pairs + (7 - kinds).max(0)
}

pub fn shanten_orphans(c: &Counts) -> i32 {
    let have = ORPHANS.iter().filter(|&&t| c[t as usize] > 0).count() as i32;
    let pair = ORPHANS.iter().any(|&t| c[t as usize] >= 2);
    13 - have - i32::from(pair)
}

/// The lowest shanten over every hand shape.
pub fn shanten(c: &Counts, k: usize) -> i32 {
    let mut s = shanten_regular(c, k);
    if k == 4 {
        s = s.min(shanten_seven_pairs(c)).min(shanten_orphans(c));
    }
    s
}
