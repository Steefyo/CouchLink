//! Poker hand evaluation. A card is `rank * 4 + suit` with ranks 0 (two)
//! to 12 (ace). `eval` scores the best five-card hand inside any 2–7 cards
//! as one number: bigger is better, equal is a tie.
//!
//! Score layout: category << 20, then up to five ranks (+1) four bits each,
//! most important first. Categories: 0 high card, 1 pair, 2 two pair,
//! 3 three of a kind, 4 straight, 5 flush, 6 full house, 7 four of a kind,
//! 8 straight flush.

pub const CATEGORIES: [&str; 9] = [
    "High card", "Pair", "Two pair", "Three of a kind", "Straight", "Flush", "Full house", "Four of a kind",
    "Straight flush",
];
const ONE: [&str; 13] = ["Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Jack", "Queen", "King", "Ace"];
const MANY: [&str; 13] =
    ["Twos", "Threes", "Fours", "Fives", "Sixes", "Sevens", "Eights", "Nines", "Tens", "Jacks", "Queens", "Kings", "Aces"];

fn pack(cat: u32, ks: &[usize]) -> u32 {
    let mut v = cat << 20;
    for (i, &k) in ks.iter().take(5).enumerate() {
        v |= ((k + 1) as u32) << (16 - 4 * i);
    }
    v
}

/// Highest card of a five-in-a-row in a rank bit mask (the wheel is five high).
fn straight_high(mask: u16) -> Option<usize> {
    for h in (4..=12).rev() {
        if (mask >> (h - 4)) & 0x1F == 0x1F {
            return Some(h);
        }
    }
    (mask & 0x100F == 0x100F).then_some(3)
}

fn top(mask: u16, n: usize) -> Vec<usize> {
    (0..13).rev().filter(|&r| mask & (1 << r) != 0).take(n).collect()
}

pub fn eval(cards: &[u8]) -> u32 {
    let mut cnt = [0u8; 13];
    let mut suits = [0u16; 4];
    let mut mask = 0u16;
    for &c in cards {
        let r = (c >> 2) as usize;
        cnt[r] += 1;
        suits[(c & 3) as usize] |= 1 << r;
        mask |= 1 << r;
    }
    let mut flush = None;
    for &sm in &suits {
        if sm.count_ones() >= 5 {
            if let Some(h) = straight_high(sm) {
                return pack(8, &[h]);
            }
            flush = Some(top(sm, 5));
        }
    }
    let of = |n: u8| -> Vec<usize> { (0..13).rev().filter(|&r| cnt[r] == n).collect() };
    let without = |skip: &[usize], n: usize| -> Vec<usize> {
        (0..13).rev().filter(|&r| cnt[r] > 0 && !skip.contains(&r)).take(n).collect()
    };
    let quads = of(4);
    let trips = of(3);
    let pairs = of(2);
    if let Some(&q) = quads.first() {
        let mut ks = vec![q];
        ks.extend(without(&[q], 1));
        return pack(7, &ks);
    }
    if let Some(&t) = trips.first() {
        if let Some(&p) = trips.get(1).or(pairs.first()) {
            return pack(6, &[t, p]);
        }
    }
    if let Some(f) = flush {
        return pack(5, &f);
    }
    if let Some(h) = straight_high(mask) {
        return pack(4, &[h]);
    }
    if let Some(&t) = trips.first() {
        let mut ks = vec![t];
        ks.extend(without(&[t], 2));
        return pack(3, &ks);
    }
    if pairs.len() >= 2 {
        let (a, b) = (pairs[0], pairs[1]);
        let mut ks = vec![a, b];
        ks.extend(without(&[a, b], 1));
        return pack(2, &ks);
    }
    if let Some(&p) = pairs.first() {
        let mut ks = vec![p];
        ks.extend(without(&[p], 3));
        return pack(1, &ks);
    }
    pack(0, &top(mask, 5))
}

pub fn category(score: u32) -> u32 {
    score >> 20
}

fn rank_at(score: u32, i: usize) -> usize {
    (((score >> (16 - 4 * i)) & 0xF) as usize).saturating_sub(1)
}

/// "Pair of Kings", "Full house, Queens over Fours", "Royal flush"…
pub fn describe(score: u32) -> String {
    let k = |i| rank_at(score, i);
    match category(score) {
        8 if k(0) == 12 => "Royal flush".into(),
        8 => format!("Straight flush, {} high", ONE[k(0)]),
        7 => format!("Four {}", MANY[k(0)]),
        6 => format!("Full house, {} over {}", MANY[k(0)], MANY[k(1)]),
        5 => format!("Flush, {} high", ONE[k(0)]),
        4 => format!("Straight, {} high", ONE[k(0)]),
        3 => format!("Three {}", MANY[k(0)]),
        2 => format!("Two pair, {} and {}", MANY[k(0)], MANY[k(1)]),
        1 => format!("Pair of {}", MANY[k(0)]),
        _ => format!("{} high", ONE[k(0)]),
    }
}

/// The best five cards out of up to seven, with their score.
pub fn best_five(cards: &[u8]) -> (u32, Vec<u8>) {
    if cards.len() <= 5 {
        return (eval(cards), cards.to_vec());
    }
    let n = cards.len();
    let mut best = (0, vec![]);
    for m in 0u32..(1 << n) {
        if m.count_ones() != 5 {
            continue;
        }
        let five: Vec<u8> = (0..n).filter(|&i| m & (1 << i) != 0).map(|i| cards[i]).collect();
        let s = eval(&five);
        if best.1.is_empty() || s > best.0 {
            best = (s, five);
        }
    }
    best
}
